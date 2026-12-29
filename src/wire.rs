use std::{
    borrow::Cow,
    error::Error,
    ops::Range,
    str,
    sync::{Arc, Mutex, Weak},
};

use bytes::{Buf, Bytes, BytesMut};
use postgres_protocol::{
    IsNull,
    message::{backend::Header, frontend},
};
use postgres_types::{FromSql, Type, WrongType};

use crate::error::{DatabaseError, ProtocolError, SubmitError};
use crate::params::Bindings;

pub(crate) const HEADER_LEN: usize = 5;
/// Byte limit for grouping multiple `DataRow` frames into a batch.
pub(crate) const TARGET_ROW_BATCH_BYTES: usize = 32 * 1024;
const MIN_REUSABLE_BATCH_BYTES: usize = 8 * 1024;
/// Maximum number of idle buffers per batch pool.
const MAX_FREE_BATCH_BUFFERS: usize = 4;
const BINARY_RESULT_FORMAT: i16 = 1;

/// Metadata for a column in a query result.
#[derive(Debug)]
pub struct ColumnMeta {
    name: String,
    type_oid: u32,
    format: i16,
}

impl ColumnMeta {
    #[cfg(test)]
    pub(crate) fn binary(name: &str, ty: &Type) -> Self {
        Self {
            name: name.to_owned(),
            type_oid: ty.oid(),
            format: BINARY_RESULT_FORMAT,
        }
    }

    #[inline]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[inline]
    pub fn type_oid(&self) -> u32 {
        self.type_oid
    }
}

/// The reason a query result row could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeErrorKind {
    /// The result has fewer columns than the declared tuple requires.
    ColumnCountMismatch,
    /// The requested column index is out of range.
    ColumnNotFound,
    /// The column's PostgreSQL type differs from the declared or accepted type.
    TypeMismatch,
    /// The column is not in binary format.
    UnsupportedFormat,
    /// The client could not resolve the column's PostgreSQL type OID.
    UnknownType,
    /// The Rust type's [`FromSql`] implementation could not decode the value.
    ValueDecode,
    /// The caller created the error with [`DecodeError::custom`].
    Custom,
}

#[derive(Debug, thiserror::Error)]
enum ColumnDecodeError {
    #[error("index out of range")]
    ColumnNotFound,
    #[error("{0}")]
    TypeMismatch(#[source] WrongType),
    #[error("expected PostgreSQL type OID {expected}, received {actual}")]
    TypeOidMismatch { expected: u32, actual: u32 },
    #[error("value is not in binary format")]
    UnsupportedFormat,
    #[error("unknown PostgreSQL type OID {0}")]
    UnknownType(u32),
    #[error("{0}")]
    ValueDecode(#[source] Box<dyn Error + Send + Sync>),
}

#[derive(Debug)]
enum DecodeFailure {
    ColumnCountMismatch {
        expected: usize,
        actual: usize,
    },
    Column {
        index: usize,
        error: ColumnDecodeError,
    },
    Custom(Box<dyn Error + Send + Sync>),
}

/// An error while decoding a query result row.
#[derive(Debug)]
pub struct DecodeError(DecodeFailure);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            DecodeFailure::ColumnCountMismatch { expected, actual } => {
                write!(
                    f,
                    "expected at least {expected} PostgreSQL result columns, received {actual}"
                )
            }
            DecodeFailure::Column { index, .. } => {
                write!(f, "failed to decode PostgreSQL column {index}")
            }
            DecodeFailure::Custom(_) => f.write_str("failed to decode a PostgreSQL result row"),
        }
    }
}

impl Error for DecodeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(match &self.0 {
            DecodeFailure::ColumnCountMismatch { .. } => return None,
            DecodeFailure::Column { error, .. } => error.source().unwrap_or(error),
            DecodeFailure::Custom(error) => error.as_ref(),
        })
    }
}

impl DecodeError {
    /// Returns the reason decoding failed.
    pub fn kind(&self) -> DecodeErrorKind {
        match &self.0 {
            DecodeFailure::ColumnCountMismatch { .. } => DecodeErrorKind::ColumnCountMismatch,
            DecodeFailure::Column { error, .. } => match error {
                ColumnDecodeError::ColumnNotFound => DecodeErrorKind::ColumnNotFound,
                ColumnDecodeError::TypeMismatch(_) | ColumnDecodeError::TypeOidMismatch { .. } => {
                    DecodeErrorKind::TypeMismatch
                }
                ColumnDecodeError::UnsupportedFormat => DecodeErrorKind::UnsupportedFormat,
                ColumnDecodeError::UnknownType(_) => DecodeErrorKind::UnknownType,
                ColumnDecodeError::ValueDecode(_) => DecodeErrorKind::ValueDecode,
            },
            DecodeFailure::Custom(_) => DecodeErrorKind::Custom,
        }
    }

    /// Returns the zero-based index of the column where decoding failed, if any.
    pub fn column_index(&self) -> Option<usize> {
        match self.0 {
            DecodeFailure::Column { index, .. } => Some(index),
            DecodeFailure::ColumnCountMismatch { .. } | DecodeFailure::Custom(_) => None,
        }
    }

    /// Creates a row decoding error from a message or underlying error.
    pub fn custom(source: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self(DecodeFailure::Custom(source.into()))
    }

    fn at_column(index: usize, error: ColumnDecodeError) -> Self {
        Self(DecodeFailure::Column { index, error })
    }
}

pub(crate) fn check_compatibility(
    columns: &[ColumnMeta],
    expected_oids: &[u32],
) -> Result<(), DecodeError> {
    if columns.len() < expected_oids.len() {
        return Err(DecodeError(DecodeFailure::ColumnCountMismatch {
            expected: expected_oids.len(),
            actual: columns.len(),
        }));
    }

    for (index, (column, &expected)) in columns.iter().zip(expected_oids).enumerate() {
        if column.format != BINARY_RESULT_FORMAT {
            return Err(DecodeError::at_column(
                index,
                ColumnDecodeError::UnsupportedFormat,
            ));
        }
        let actual = column.type_oid;
        if actual != expected {
            return Err(DecodeError::at_column(
                index,
                ColumnDecodeError::TypeOidMismatch { expected, actual },
            ));
        }
    }
    Ok(())
}

pub(crate) fn decode_value<'row, T: FromSql<'row>>(
    index: usize,
    ty: &Type,
    raw: Option<&'row [u8]>,
) -> Result<T, DecodeError> {
    T::from_sql_nullable(ty, raw)
        .map_err(|error| DecodeError::at_column(index, ColumnDecodeError::ValueDecode(error)))
}

/// A borrowed query result row
#[derive(Debug)]
pub struct Row<'row> {
    columns: &'row [ColumnMeta],
    data: &'row [u8],
    value_ranges: &'row [Option<Range<usize>>],
}

impl<'row> Row<'row> {
    pub(crate) fn new(
        columns: &'row [ColumnMeta],
        data: &'row [u8],
        value_ranges: &'row mut Vec<Option<Range<usize>>>,
    ) -> Result<Self, ProtocolError> {
        let mut remaining = data;
        let count = remaining
            .try_get_u16()
            .map_err(|source| ProtocolError::with_source("missing DataRow column count", source))?;

        if usize::from(count) != columns.len() {
            return Err(ProtocolError::new(
                "DataRow and RowDescription column counts differ",
            ));
        }

        value_ranges.clear();
        value_ranges.reserve(columns.len());

        for _ in 0..count {
            let length = remaining.try_get_i32().map_err(|source| {
                ProtocolError::with_source("missing DataRow value length", source)
            })?;

            if length == -1 {
                value_ranges.push(None);
                continue;
            }

            let length = usize::try_from(length)
                .map_err(|_| ProtocolError::new("invalid DataRow value length"))?;

            let offset = data.len() - remaining.len();

            remaining = remaining
                .get(length..)
                .ok_or(ProtocolError::new("truncated DataRow value"))?;

            let end = offset + length;
            value_ranges.push(Some(offset..end));
        }

        if !remaining.is_empty() {
            return Err(ProtocolError::new("trailing data in DataRow"));
        }

        Ok(Self {
            columns,
            data,
            value_ranges,
        })
    }

    #[inline]
    pub fn columns(&self) -> &'row [ColumnMeta] {
        self.columns
    }

    /// Returns the raw value at the zero-based column index.
    /// `None` means SQL `NULL`.
    #[inline]
    fn try_get_raw(&self, index: usize) -> Result<Option<&'row [u8]>, DecodeError> {
        let range = self
            .value_ranges
            .get(index)
            .ok_or_else(|| DecodeError::at_column(index, ColumnDecodeError::ColumnNotFound))?;

        Ok(range.as_ref().map(|range| &self.data[range.clone()]))
    }

    #[inline(always)]
    pub(crate) fn raw_value(&self, index: usize) -> Option<&'row [u8]> {
        self.value_ranges[index]
            .as_ref()
            .map(|range| &self.data[range.clone()])
    }

    /// Decodes the value at the zero-based column index as `T`.
    pub fn try_get<T: FromSql<'row>>(&self, index: usize) -> Result<T, DecodeError> {
        let raw = self.try_get_raw(index)?;
        let column = &self.columns[index];

        if column.format != BINARY_RESULT_FORMAT {
            return Err(DecodeError::at_column(
                index,
                ColumnDecodeError::UnsupportedFormat,
            ));
        }

        let ty = Type::from_oid(column.type_oid).ok_or_else(|| {
            DecodeError::at_column(index, ColumnDecodeError::UnknownType(column.type_oid))
        })?;

        if !T::accepts(&ty) {
            return Err(DecodeError::at_column(
                index,
                ColumnDecodeError::TypeMismatch(WrongType::new::<T>(ty)),
            ));
        }

        decode_value(index, &ty, raw)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransactionStatus {
    Idle,
    InTransaction,
    Failed,
}

impl TransactionStatus {
    pub(crate) fn parse_ready_for_query(body: &[u8]) -> Result<Self, ProtocolError> {
        match body {
            [b'I'] => Ok(Self::Idle),
            [b'T'] => Ok(Self::InTransaction),
            [b'E'] => Ok(Self::Failed),
            [status] => Err(ProtocolError::new(format!(
                "ReadyForQuery has unknown transaction status 0x{status:02X}"
            ))),
            _ => {
                let actual = body.len();
                Err(ProtocolError::new(format!(
                    "ReadyForQuery body has {actual} bytes, expected one transaction status byte"
                )))
            }
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::InTransaction => "in a transaction",
            Self::Failed => "in a failed transaction",
        }
    }
}

#[derive(PartialEq, Eq)]
pub(crate) enum CommandTag {
    Begin,
    Savepoint,
    Release,
    Commit,
    Rollback,
    DiscardAll,
    Other(Option<u64>),
}

impl CommandTag {
    fn parse(tag: &str) -> Self {
        match tag {
            "BEGIN" => Self::Begin,
            "SAVEPOINT" => Self::Savepoint,
            "RELEASE" => Self::Release,
            "COMMIT" => Self::Commit,
            "ROLLBACK" => Self::Rollback,
            "DISCARD ALL" => Self::DiscardAll,
            _ => Self::Other(tag.rsplit(' ').next().and_then(|count| count.parse().ok())),
        }
    }

    pub(crate) fn row_count(&self) -> Option<u64> {
        match *self {
            Self::Other(count) => count,
            _ => None,
        }
    }

    pub(crate) fn diagnostic_label(&self) -> &'static str {
        match self {
            Self::Begin => "BEGIN",
            Self::Savepoint => "SAVEPOINT",
            Self::Release => "RELEASE",
            Self::Commit => "COMMIT",
            Self::Rollback => "ROLLBACK",
            Self::DiscardAll => "DISCARD ALL",
            Self::Other(_) => "another command",
        }
    }
}

/// Parses the message tag and total frame length, including the tag byte.
///
/// Returns `None` while the header is incomplete.
/// The frame body may still be incomplete.
pub(crate) fn parse_frame_header(data: &[u8]) -> Result<Option<(u8, usize)>, ProtocolError> {
    let header = Header::parse(data).map_err(|source| {
        ProtocolError::with_source("invalid PostgreSQL message header", source)
    })?;
    Ok(header.map(|header| (header.tag(), header.len() as usize + 1)))
}

type BatchBuffers = Mutex<Vec<Vec<u8>>>;

/// Holds a copy of the row frames or shares their allocation with the receive buffer.
enum BatchStorage {
    Owned {
        frames: Vec<u8>,
        recycle: Weak<BatchBuffers>,
    },
    Shared(Bytes),
}

/// A batch of complete PostgreSQL `DataRow` frames.
pub(crate) struct RowFrames {
    storage: BatchStorage,
    offset: usize,
}

impl RowFrames {
    /// Creates a batch that shares memory with the receive buffer.
    /// The caller checks that each `DataRow` frame is complete before passing the frames to this method.
    pub(crate) fn shared(frames: Bytes) -> Self {
        Self {
            storage: BatchStorage::Shared(frames),
            offset: 0,
        }
    }

    fn frames(&self) -> &[u8] {
        match &self.storage {
            BatchStorage::Owned { frames, .. } => frames,
            BatchStorage::Shared(frames) => frames,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.offset == self.frames().len()
    }

    /// Borrows the next `DataRow` body so the caller can decode its columns.
    ///
    /// # Panics
    ///
    /// Panics if the batch has no unread rows.
    #[inline]
    pub(crate) fn next_row(&mut self) -> &[u8] {
        let length_start = self.offset + 1;
        let body_start = self.offset + HEADER_LEN;
        let mut length_bytes = &self.frames()[length_start..body_start];
        // The wire length includes the length field and body.
        let wire_length = length_bytes.get_u32() as usize;
        let frame_end = length_start + wire_length;
        self.offset = frame_end;
        &self.frames()[body_start..frame_end]
    }
}

impl Drop for RowFrames {
    fn drop(&mut self) {
        if let BatchStorage::Owned { frames, recycle } = &mut self.storage
            && let Some(pool) = recycle.upgrade()
        {
            let mut free = pool.lock().unwrap();
            if free.len() < MAX_FREE_BATCH_BUFFERS && frames.capacity() <= TARGET_ROW_BATCH_BYTES {
                frames.clear();
                free.push(std::mem::take(frames));
            }
        }
    }
}

/// Recycles buffers to reduce allocations for row batches that need their own storage.
#[derive(Default)]
pub(crate) struct BatchBufferPool {
    free: Option<Arc<BatchBuffers>>,
}

impl BatchBufferPool {
    pub(crate) fn copy_from_slice(&mut self, frames: &[u8]) -> RowFrames {
        if !(MIN_REUSABLE_BATCH_BYTES..=TARGET_ROW_BATCH_BYTES).contains(&frames.len()) {
            return RowFrames {
                storage: BatchStorage::Owned {
                    frames: frames.to_vec(),
                    recycle: Weak::new(),
                },
                offset: 0,
            };
        }

        let pool = self.free.get_or_insert_with(Arc::default);
        let mut storage = {
            let mut free = pool.lock().unwrap();
            if let Some(index) = free
                .iter()
                .position(|buffer| buffer.capacity() >= frames.len())
            {
                free.swap_remove(index)
            } else {
                free.pop().unwrap_or_default()
            }
        };
        storage.reserve_exact(frames.len());
        storage.extend_from_slice(frames);
        RowFrames {
            storage: BatchStorage::Owned {
                frames: storage,
                recycle: Arc::downgrade(pool),
            },
            offset: 0,
        }
    }
}

fn read_cstr<'a>(data: &mut &'a [u8]) -> Option<&'a [u8]> {
    let end = data.iter().position(|&byte| byte == 0)?;
    let string = &data[..end];
    *data = &data[end + 1..];
    Some(string)
}

#[derive(Debug)]
pub(crate) enum BackendDecodeError {
    Protocol(ProtocolError),
    UnsupportedClientEncoding { reported: String },
}

impl From<ProtocolError> for BackendDecodeError {
    fn from(error: ProtocolError) -> Self {
        Self::Protocol(error)
    }
}

pub(crate) fn validate_parameter_status(mut data: &[u8]) -> Result<(), BackendDecodeError> {
    let name =
        read_cstr(&mut data).ok_or(ProtocolError::new("unterminated ParameterStatus name"))?;
    let name = str::from_utf8(name).map_err(|source| {
        ProtocolError::with_source("invalid UTF-8 ParameterStatus name", source)
    })?;
    let value =
        read_cstr(&mut data).ok_or(ProtocolError::new("unterminated ParameterStatus value"))?;
    let value = str::from_utf8(value).map_err(|source| {
        ProtocolError::with_source("invalid UTF-8 ParameterStatus value", source)
    })?;
    if !data.is_empty() {
        return Err(ProtocolError::new("trailing data in ParameterStatus").into());
    }

    if name == "client_encoding" && !matches!(value, "UTF8" | "UNICODE") {
        return Err(BackendDecodeError::UnsupportedClientEncoding {
            reported: value.to_owned(),
        });
    }

    Ok(())
}

pub(crate) struct RowDescription<'a> {
    count: usize,
    data: &'a [u8],
}

impl<'a> RowDescription<'a> {
    const TABLE_OID_AND_COLUMN_NUMBER: usize = size_of::<u32>() + size_of::<i16>();
    const TYPE_SIZE_AND_MODIFIER: usize = size_of::<i16>() + size_of::<i32>();
    const FIXED_COLUMN_BYTES: usize = Self::TABLE_OID_AND_COLUMN_NUMBER
        + size_of::<u32>()
        + Self::TYPE_SIZE_AND_MODIFIER
        + size_of::<i16>();

    fn parse(mut data: &'a [u8]) -> Result<Self, ProtocolError> {
        // Even an empty column name ends with a NUL byte.
        const MIN_COLUMN_BYTES: usize = 1 + RowDescription::FIXED_COLUMN_BYTES;

        let count = data.try_get_u16().map_err(|source| {
            ProtocolError::with_source("missing RowDescription column count", source)
        })?;
        let count = usize::from(count);
        if count > data.len() / MIN_COLUMN_BYTES {
            return Err(ProtocolError::new("truncated RowDescription"));
        }
        Ok(Self { count, data })
    }

    fn read_column_name(data: &mut &'a [u8]) -> Option<&'a [u8]> {
        let Some((prefix, tail)) = data.split_first_chunk::<16>() else {
            return read_cstr(data);
        };

        // Compare the whole prefix so the compiler can vectorize the NUL search.
        let mut mask = 0_u16;
        for (index, &byte) in prefix.iter().enumerate() {
            mask |= u16::from(byte == 0) << index;
        }

        let end = if mask != 0 {
            mask.trailing_zeros() as usize
        } else {
            prefix.len() + tail.iter().position(|&byte| byte == 0)?
        };

        let name = &data[..end];
        *data = &data[end + 1..];
        Some(name)
    }

    fn visit(self, mut visit: impl FnMut(&str, u32, i16)) -> Result<(), ProtocolError> {
        let Self { count, mut data } = self;
        for _ in 0..count {
            let name = Self::read_column_name(&mut data).ok_or(ProtocolError::new(
                "unterminated RowDescription column name",
            ))?;
            let name = str::from_utf8(name).map_err(|source| {
                ProtocolError::with_source("invalid UTF-8 RowDescription column name", source)
            })?;
            if data.len() < Self::FIXED_COLUMN_BYTES {
                return Err(ProtocolError::new("truncated RowDescription column"));
            }
            data.advance(Self::TABLE_OID_AND_COLUMN_NUMBER);
            let type_oid = data.get_u32();
            data.advance(Self::TYPE_SIZE_AND_MODIFIER);
            let format = data.get_i16();
            if !matches!(format, 0 | 1) {
                return Err(ProtocolError::new("invalid RowDescription format"));
            }
            visit(name, type_oid, format);
        }

        if !data.is_empty() {
            return Err(ProtocolError::new("trailing data in RowDescription"));
        }
        Ok(())
    }

    pub(crate) fn validate(self) -> Result<(), ProtocolError> {
        self.visit(|_, _, _| {})
    }

    pub(crate) fn collect_columns(self) -> Result<Box<[ColumnMeta]>, ProtocolError> {
        let mut columns = Vec::with_capacity(self.count);
        self.visit(|name, type_oid, format| {
            columns.push(ColumnMeta {
                name: name.to_owned(),
                type_oid,
                format,
            });
        })?;
        Ok(columns.into_boxed_slice())
    }

    pub(crate) fn prepared_columns(self) -> Result<Option<Arc<[ColumnMeta]>>, ProtocolError> {
        let mut columns = self.collect_columns()?;
        if columns.is_empty() {
            return Ok(None);
        }

        // Describe Statement reports text format because Bind has yet to request binary results.
        for column in &mut columns {
            column.format = BINARY_RESULT_FORMAT;
        }
        Ok(Some(columns.into()))
    }
}

pub(crate) fn parse_error(mut data: &[u8]) -> Result<(DatabaseError, bool), ProtocolError> {
    let mut sqlstate = None;
    let mut message = None;
    let mut fatal = false;

    while let Some((&field, remaining)) = data.split_first() {
        data = remaining;

        if field == 0 {
            if !data.is_empty() {
                return Err(ProtocolError::new("trailing data in ErrorResponse"));
            }
            let sqlstate =
                sqlstate.ok_or(ProtocolError::new("missing SQLSTATE in ErrorResponse"))?;
            let message = message.ok_or(ProtocolError::new("missing message in ErrorResponse"))?;
            let error = DatabaseError::new(sqlstate, message)?;
            return Ok((error, fatal));
        }

        let value =
            read_cstr(&mut data).ok_or(ProtocolError::new("unterminated ErrorResponse field"))?;

        match field {
            b'C' => sqlstate = Some(value),
            b'M' => message = Some(value),
            b'V' if matches!(value, b"FATAL" | b"PANIC") => fatal = true,
            _ => {}
        }
    }
    Err(ProtocolError::new("unterminated ErrorResponse"))
}

pub(crate) fn parse_parameter_oids(
    mut body: &[u8],
) -> Result<impl ExactSizeIterator<Item = u32> + Clone + '_, ProtocolError> {
    let count = body.try_get_u16().map_err(|source| {
        ProtocolError::with_source("missing ParameterDescription count", source)
    })?;
    let (oids, remainder) = body.as_chunks::<4>();
    if oids.len() != usize::from(count) || !remainder.is_empty() {
        return Err(ProtocolError::new("invalid ParameterDescription length"));
    }
    Ok(oids.iter().copied().map(u32::from_be_bytes))
}

fn backend_message_name(tag: u8) -> Cow<'static, str> {
    Cow::Borrowed(match tag {
        b'1' => "ParseComplete",
        b'2' => "BindComplete",
        b'3' => "CloseComplete",
        b'A' => "NotificationResponse",
        b'C' => "CommandComplete",
        b'D' => "DataRow",
        b'E' => "ErrorResponse",
        b'G' => "CopyInResponse",
        b'H' => "CopyOutResponse",
        b'I' => "EmptyQueryResponse",
        b'K' => "BackendKeyData",
        b'N' => "NoticeResponse",
        b'R' => "AuthenticationRequest",
        b'S' => "ParameterStatus",
        b'T' => "RowDescription",
        b'V' => "FunctionCallResponse",
        b'W' => "CopyBothResponse",
        b'Z' => "ReadyForQuery",
        b'c' => "CopyDone",
        b'd' => "CopyData",
        b'n' => "NoData",
        b's' => "PortalSuspended",
        b't' => "ParameterDescription",
        b'v' => "NegotiateProtocolVersion",
        _ => return Cow::Owned(format!("backend message with tag 0x{tag:02X}")),
    })
}

pub(crate) enum BackendMessage<'a> {
    Ready(TransactionStatus),
    Error { error: DatabaseError, fatal: bool },
    RowDescription(RowDescription<'a>),
    NoData,
    Complete(CommandTag),
    EmptyQuery,
    Other(u8),
}

impl<'a> BackendMessage<'a> {
    pub(crate) fn name(&self) -> Cow<'static, str> {
        let tag = match self {
            Self::Ready(_) => b'Z',
            Self::Error { .. } => b'E',
            Self::RowDescription(_) => b'T',
            Self::NoData => b'n',
            Self::Complete(_) => b'C',
            Self::EmptyQuery => b'I',
            Self::Other(tag) => *tag,
        };
        backend_message_name(tag)
    }

    pub(crate) fn decode(tag: u8, body: &'a [u8]) -> Result<Self, BackendDecodeError> {
        let message = match tag {
            b'Z' => Self::Ready(TransactionStatus::parse_ready_for_query(body)?),
            b'E' => {
                let (error, fatal) = parse_error(body)?;
                Self::Error { error, fatal }
            }
            b'T' => Self::RowDescription(RowDescription::parse(body)?),
            b'S' => {
                validate_parameter_status(body)?;
                Self::Other(tag)
            }
            b'n' if body.is_empty() => Self::NoData,
            b'C' => {
                let mut data = body;
                let tag = read_cstr(&mut data)
                    .ok_or(ProtocolError::new("unterminated CommandComplete tag"))?;
                let tag = str::from_utf8(tag).map_err(|source| {
                    ProtocolError::with_source("invalid UTF-8 CommandComplete tag", source)
                })?;
                if !data.is_empty() {
                    return Err(ProtocolError::new("trailing data in CommandComplete").into());
                }
                Self::Complete(CommandTag::parse(tag))
            }
            b'I' if body.is_empty() => Self::EmptyQuery,
            b'1' | b'2' | b'3' | b'I' | b'n' if !body.is_empty() => {
                let name = backend_message_name(tag);
                let actual = body.len();
                let message = format!("{name} body has {actual} bytes, expected an empty body");
                return Err(ProtocolError::new(message).into());
            }
            _ => Self::Other(tag),
        };
        Ok(message)
    }
}

/// Maxium size of a `Parse` or `Bind` frame that PostgreSQL accepts.
const MAX_PARSE_BIND_MESSAGE_BYTES: usize = (1 << 30) - 1;

fn check_parse_length(name_bytes: usize, sql_bytes: usize, count: u16) -> Result<(), SubmitError> {
    let terminator_bytes = 2;
    let parameter_type_bytes = size_of::<u16>() + usize::from(count) * size_of::<u32>();
    let overhead = HEADER_LEN + terminator_bytes + parameter_type_bytes;
    let size = overhead
        .saturating_add(name_bytes)
        .saturating_add(sql_bytes);
    if size > MAX_PARSE_BIND_MESSAGE_BYTES {
        return Err(SubmitError::message_too_large(
            "Parse",
            MAX_PARSE_BIND_MESSAGE_BYTES,
        ));
    }
    Ok(())
}

fn write_parse_message(
    sql: &str,
    name: &str,
    param_types: impl ExactSizeIterator<Item = u32>,
    buffer: &mut BytesMut,
) -> Result<(), SubmitError> {
    let count = u16::try_from(param_types.len())
        .expect("parameter tuples should contain at most 21 parameters");
    check_parse_length(name.len(), sql.len(), count)?;
    frontend::parse(name, sql, param_types, buffer).map_err(|_| SubmitError::SqlContainsNul)
}

/// Whether to send a `Describe` message for the portal before `Execute`.
pub(crate) enum PortalDescription {
    Include,
    Omit,
}

pub(crate) enum Query<'a> {
    Text { sql: &'a str, oids: &'a [u32] },
    Prepared { statement_name: &'a str },
}

#[derive(Debug, thiserror::Error)]
#[error("PostgreSQL Bind message exceeds the size limit")]
struct BindLimitExceeded;

impl From<BindLimitExceeded> for SubmitError {
    fn from(_: BindLimitExceeded) -> Self {
        SubmitError::message_too_large("Bind", MAX_PARSE_BIND_MESSAGE_BYTES)
    }
}

fn remaining_bind_bytes(remaining: usize, encoded: usize) -> Result<usize, BindLimitExceeded> {
    remaining.checked_sub(encoded).ok_or(BindLimitExceeded)
}

const BIND_VALUE_LENGTH_BYTES: usize = size_of::<i32>();
const BIND_RESULT_FORMAT_BYTES: usize = size_of::<u16>() + size_of::<i16>();

fn bind_value_budget(name_bytes: usize, params: &Bindings<'_>) -> Result<usize, SubmitError> {
    let terminator_bytes = 2;
    let parameter_format_bytes = size_of::<u16>() + params.formats.len() * size_of::<i16>();
    let parameter_length_bytes = size_of::<u16>() + params.values.len() * BIND_VALUE_LENGTH_BYTES;
    let overhead = HEADER_LEN
        + terminator_bytes
        + parameter_format_bytes
        + parameter_length_bytes
        + BIND_RESULT_FORMAT_BYTES;
    let overhead = overhead.saturating_add(name_bytes);
    remaining_bind_bytes(MAX_PARSE_BIND_MESSAGE_BYTES, overhead).map_err(SubmitError::from)
}

#[derive(Debug, thiserror::Error)]
#[error("failed to encode query parameter ${parameter}")]
struct ParameterEncodeError {
    parameter: usize,
    #[source]
    source: Box<dyn Error + Send + Sync>,
}

pub(crate) fn query(
    query: Query<'_>,
    params: &Bindings<'_>,
    description: PortalDescription,
) -> Result<Bytes, SubmitError> {
    let mut buffer = BytesMut::new();

    let name = match query {
        Query::Text { sql, oids } => {
            write_parse_message(sql, "", oids.iter().copied(), &mut buffer)?;
            ""
        }
        Query::Prepared { statement_name } => statement_name,
    };

    let mut value_budget = bind_value_budget(name.len(), params)?;
    let describe_portal = matches!(description, PortalDescription::Include);
    let describe_bytes = if describe_portal {
        HEADER_LEN + 2 // Portal discriminator and NUL for the unnamed portal.
    } else {
        0
    };
    let execute_bytes = HEADER_LEN + 1 + size_of::<i32>(); // Portal name terminator and row limit.
    let sync_bytes = HEADER_LEN;
    let bind_overhead = MAX_PARSE_BIND_MESSAGE_BYTES - value_budget;
    // Ignore oversized hints and check the actual size during encoding.
    let size_hint = if params.size_hint <= value_budget {
        params.size_hint
    } else {
        0
    };
    buffer.reserve(bind_overhead + size_hint + describe_bytes + execute_bytes + sync_bytes);

    let mut parameter = 0;
    frontend::bind(
        "",
        name,
        params.formats.iter().copied(),
        params.values,
        |value, buffer| {
            parameter += 1;
            let start = buffer.len();
            match value.encode(buffer)? {
                postgres_types::IsNull::Yes => {
                    buffer.truncate(start);
                    Ok(IsNull::Yes)
                }
                postgres_types::IsNull::No => {
                    value_budget = remaining_bind_bytes(value_budget, buffer.len() - start)?;
                    Ok(IsNull::No)
                }
            }
        },
        [BINARY_RESULT_FORMAT],
        &mut buffer,
    )
    .map_err(|error| match error {
        frontend::BindError::Conversion(error) if error.is::<BindLimitExceeded>() => {
            BindLimitExceeded.into()
        }
        frontend::BindError::Conversion(source) => {
            SubmitError::Encode(Arc::new(ParameterEncodeError { parameter, source }))
        }
        frontend::BindError::Serialization(error) => {
            SubmitError::encode("failed to encode PostgreSQL message Bind", error)
        }
    })?;

    if describe_portal {
        frontend::describe(b'P', "", &mut buffer).expect(
            "Describe for the unnamed portal should always fit and contain no embedded NUL",
        );
    }
    frontend::execute("", 0, &mut buffer)
        .expect("Execute for the unnamed portal should always fit and contain no embedded NUL");
    frontend::sync(&mut buffer);
    Ok(buffer.freeze())
}

pub(crate) fn prepare(sql: &str, name: &str, oids: &[u32]) -> Result<Bytes, SubmitError> {
    let mut buffer = BytesMut::new();
    write_parse_message(sql, name, oids.iter().copied(), &mut buffer)?;
    frontend::describe(b'S', name, &mut buffer)
        .expect("the name accepted by Parse should also fit in Describe without embedded NUL");
    frontend::sync(&mut buffer);
    Ok(buffer.freeze())
}

pub(crate) fn close(name: &str) -> Bytes {
    let mut buffer = BytesMut::new();
    frontend::close(b'S', name, &mut buffer)
        .expect("the generated statement name should fit in Close without embedded NUL");
    frontend::sync(&mut buffer);
    buffer.freeze()
}

#[cfg(test)]
pub(crate) fn simple(sql: &str) -> std::io::Result<Bytes> {
    let mut buffer = BytesMut::new();
    frontend::query(sql, &mut buffer)?;
    Ok(buffer.freeze())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::{Encode, Int4};

    #[test]
    fn parameter_status_rejects_invalid_strings_and_trailing_bytes() {
        let cases: [&[u8]; 5] = [
            b"client_encoding",
            b"client_encoding\0UTF8",
            b"application_\xff\0name\0",
            b"application_name\0\xff\0",
            b"client_encoding\0UTF8\0extra\0",
        ];
        for body in cases {
            assert!(
                matches!(
                    BackendMessage::decode(b'S', body),
                    Err(BackendDecodeError::Protocol(_))
                ),
                "expected a ParameterStatus protocol error for {body:?}"
            );
        }
    }

    #[test]
    fn parameter_status_accepts_the_unicode_alias_for_utf8() {
        assert!(BackendMessage::decode(b'S', b"client_encoding\0UNICODE\0").is_ok());
    }

    #[test]
    fn parse_and_bind_enforce_the_limit_on_the_complete_message() {
        let max_bytes = 0x3fff_ffff;
        assert!(check_parse_length(1, max_bytes - 14, 1).is_ok());
        let bind_error = <_ as Encode<(Int4, Int4)>>::with_bindings(&(0, 0), |params| {
            let cases: &[(&[i16], usize)] = &[(&[], 23), (&[1], 25), (&[0, 1], 27)];
            for &(formats, overhead) in cases {
                let bindings = Bindings { formats, ..*params };
                assert_eq!(
                    bind_value_budget(max_bytes - overhead, &bindings).unwrap(),
                    0
                );
            }
            bind_value_budget(max_bytes - 24, params).unwrap_err()
        });

        for (error, expected_message) in [
            (
                check_parse_length(1, max_bytes - 13, 1).unwrap_err(),
                "Parse",
            ),
            (bind_error, "Bind"),
        ] {
            assert!(matches!(
                error,
                SubmitError::MessageTooLarge { message, max_bytes: limit }
                    if message == expected_message && limit == max_bytes
            ));
        }
    }

    #[test]
    fn error_response_rejects_malformed_fields_and_framing() {
        let cases: &[&[u8]] = &[
            b"Mfailure\0\0",
            b"C42601\0\0",
            b"C42601\0Mfailure\0",
            b"C42601\0Mfailure",
            b"C42601\0Mfailure\0\0extra",
            b"C\0Mfailure\0\0",
            b"C4260\0Mfailure\0\0",
            b"C426010\0Mfailure\0\0",
            b"Cp0001\0Mfailure\0\0",
            b"CP000!\0Mfailure\0\0",
            b"C\xff0001\0Mfailure\0\0",
        ];
        for body in cases {
            assert!(
                matches!(
                    BackendMessage::decode(b'E', body),
                    Err(BackendDecodeError::Protocol(_))
                ),
                "expected an ErrorResponse protocol error for {body:?}"
            );
        }
    }
}
