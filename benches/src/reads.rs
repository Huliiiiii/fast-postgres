use std::fmt::Debug;

#[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
use diesel::sql_types;
use fast_postgres::{RowTypes, params};
use jiff::{Timestamp, civil::Date};
use sqlx::Row as _;

use crate::fixtures;

pub(super) type RentalHistoryRow = (i32, String, Option<String>);
pub(super) type CatalogNarrowRow = (i32, String, Date, i16, Option<i64>, Timestamp, bool);
pub(super) type CatalogWideRow = (
    i32,
    String,
    String,
    Date,
    Option<i64>,
    i32,
    i32,
    i16,
    i32,
    String,
    Timestamp,
    bool,
);
pub(super) type WideTextRow = (String,);

pub(super) trait ReadQuery: Sized + 'static {
    type Row: Debug
        + PartialEq
        + Send
        + Unpin
        + 'static
        + for<'a> zero_postgres::conversion::FromRow<'a>;

    type FastTypes: RowTypes<Values = Self::Row>;
    #[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
    type SqlType;

    const NAME: &'static str;
    #[cfg(feature = "diesel-sync")]
    const SYNC_NAME: &'static str;
    const SQL: &'static str;
    #[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
    const SQL_PARTS: (&'static str, &'static str);
    const ROW_COUNTS: &'static [i32] = &[0, 1, 10, 100, 1_000, fixtures::FILM_COUNT];

    fn expected_row(position: i32) -> Self::Row;
    fn decode_sqlx(row: sqlx::postgres::PgRow) -> Result<Self::Row, sqlx::Error>;
    fn decode_postgres(row: tokio_postgres::Row) -> Self::Row;
    fn decode_xitca(row: xitca_postgres::row::Row<'_>) -> Self::Row;
    #[cfg(feature = "diesel-sync")]
    fn decode_xitca_owned(row: xitca_postgres::row::RowOwned) -> Self::Row;
    #[cfg(feature = "diesel-sync")]
    fn libpq_rows(result: &crate::libpq::ResultSet) -> impl Iterator<Item = Self::Row>;
    #[cfg(feature = "diesel-async")]
    fn stream_diesel_async(
        connection: &mut diesel_async::AsyncPgConnection,
        parameter: i32,
        consume: impl FnMut(Self::Row) + Send,
    ) -> impl Future<Output = ()> + Send;
    #[cfg(feature = "diesel-sync")]
    fn stream_diesel(
        connection: &mut diesel::PgConnection,
        parameter: i32,
        consume: impl FnMut(Self::Row),
    );
    #[cfg(feature = "diesel-async")]
    fn load_diesel_async(
        connection: &mut diesel_async::AsyncPgConnection,
        parameter: i32,
    ) -> impl std::future::Future<Output = Vec<Self::Row>> + Send;
    #[cfg(feature = "diesel-sync")]
    fn load_diesel(connection: &mut diesel::PgConnection, parameter: i32) -> Vec<Self::Row>;
}

macro_rules! decode_sqlx_column {
    ($row:ident, $column:tt, Date) => {
        $row.try_get::<jiff_sqlx::Date, _>($column)?.to_jiff()
    };
    ($row:ident, $column:tt, Timestamptz) => {
        $row.try_get::<jiff_sqlx::Timestamp, _>($column)?.to_jiff()
    };
    ($row:ident, $column:tt, $sql_type:ident) => {
        $row.try_get($column)?
    };
}

#[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
macro_rules! decode_diesel_row {
    ($row:ident, $($column:tt => $sql_type:ident),+) => {{
        let $row: ($(decode_diesel_row!(@type $sql_type),)+) = $row;
        ($(decode_diesel_row!(@value $row.$column, $sql_type),)+)
    }};
    (@type Date) => { jiff_diesel::Date };
    (@type Timestamptz) => { jiff_diesel::Timestamp };
    (@type $sql_type:ident) => { _ };
    (@value $field:expr, Date) => { $field.to_jiff() };
    (@value $field:expr, Timestamptz) => { $field.to_jiff() };
    (@value $field:expr, $sql_type:ident) => { $field };
}

macro_rules! read_query {
    (
        $query:ident, $name:literal, $row:ty,
        $expected_row:path,
        $before:literal, $after:literal,
        $($column:tt => $sql_type:ident $(<$inner_type:ident>)?),+ $(,)?
    ) => {
        pub(super) struct $query;

        impl ReadQuery for $query {
            type Row = $row;

            type FastTypes = ($(params::$sql_type $(<params::$inner_type>)?,)+);
            #[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
            type SqlType = ($(sql_types::$sql_type $(<sql_types::$inner_type>)?,)+);

            const NAME: &'static str = $name;
            #[cfg(feature = "diesel-sync")]
            const SYNC_NAME: &'static str = concat!("sync_", $name);
            const SQL: &'static str = concat!($before, "$1", $after);
            #[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
            const SQL_PARTS: (&'static str, &'static str) = ($before, $after);

            fn expected_row(position: i32) -> Self::Row {
                $expected_row(position)
            }

            fn decode_sqlx(row: sqlx::postgres::PgRow) -> Result<Self::Row, sqlx::Error> {
                Ok(($(decode_sqlx_column!(row, $column, $sql_type),)+))
            }

            fn decode_postgres(row: tokio_postgres::Row) -> Self::Row {
                ($(row.try_get($column).unwrap(),)+)
            }

            fn decode_xitca(row: xitca_postgres::row::Row<'_>) -> Self::Row {
                ($(row.try_get($column).unwrap(),)+)
            }

            #[cfg(feature = "diesel-sync")]
            fn decode_xitca_owned(row: xitca_postgres::row::RowOwned) -> Self::Row {
                ($(row.try_get($column).unwrap(),)+)
            }

            #[cfg(feature = "diesel-sync")]
            fn libpq_rows(result: &crate::libpq::ResultSet) -> impl Iterator<Item = Self::Row> {
                use crate::libpq_queries::DecodeField;

                result
                    .rows::<{ [$($column),+].len() }>()
                    .map(|fields| ($(DecodeField::decode(fields[$column]),)+))
            }

            #[cfg(feature = "diesel-async")]
            async fn stream_diesel_async(
                connection: &mut diesel_async::AsyncPgConnection,
                parameter: i32,
                mut consume: impl FnMut(Self::Row) + Send,
            ) {
                use diesel_async::RunQueryDsl;
                use futures_util::TryStreamExt;

                let rows = crate::diesel_driver::PreparedQuery::<Self>::new(parameter)
                    .load_stream(connection)
                    .await
                    .unwrap();
                let mut rows = std::pin::pin!(rows);
                while let Some(row) = rows.try_next().await.unwrap() {
                    consume(decode_diesel_row!(row, $($column => $sql_type),+));
                }
            }

            #[cfg(feature = "diesel-async")]
            async fn load_diesel_async(
                connection: &mut diesel_async::AsyncPgConnection,
                parameter: i32,
            ) -> Vec<Self::Row> {
                use diesel_async::RunQueryDsl;

                crate::diesel_driver::PreparedQuery::<Self>::new(parameter)
                    .load(connection)
                    .await
                    .unwrap()
                    .into_iter()
                    .map(|row| decode_diesel_row!(row, $($column => $sql_type),+))
                    .collect()
            }

            #[cfg(feature = "diesel-sync")]
            fn stream_diesel(
                connection: &mut diesel::PgConnection,
                parameter: i32,
                mut consume: impl FnMut(Self::Row),
            ) {
                use diesel::RunQueryDsl;
                use diesel::pg::PgRowByRowLoadingMode;

                let rows = crate::diesel_driver::PreparedQuery::<Self>::new(parameter)
                    .load_iter::<_, PgRowByRowLoadingMode>(connection)
                    .unwrap();
                for row in rows {
                    let row = row.unwrap();
                    consume(decode_diesel_row!(row, $($column => $sql_type),+));
                }
            }

            #[cfg(feature = "diesel-sync")]
            fn load_diesel(
                connection: &mut diesel::PgConnection,
                parameter: i32,
            ) -> Vec<Self::Row> {
                use diesel::RunQueryDsl;

                crate::diesel_driver::PreparedQuery::<Self>::new(parameter)
                    .load(connection)
                    .unwrap()
                    .into_iter()
                    .map(|row| decode_diesel_row!(row, $($column => $sql_type),+))
                    .collect()
            }
        }
    };
}

read_query!(
    RentalHistory, "rental_history", RentalHistoryRow,
    fixtures::rental_history_row,
    "SELECT rental_id, title, return_date
         FROM fast_postgres_bench.rental_history
         ORDER BY rental_id DESC
         LIMIT ",
    "::integer",
    0 => Int4, 1 => Text, 2 => Nullable<Text>,
);

read_query!(
    CatalogNarrow, "catalog_narrow", CatalogNarrowRow,
    fixtures::catalog_narrow_row,
    "SELECT film_id, title, release_date, length, latest_open_rental_id, last_update, is_available
         FROM fast_postgres_bench.catalog WHERE film_id BETWEEN 1 AND ",
    "::integer ORDER BY film_id",
    0 => Int4, 1 => Text, 2 => Date, 3 => Int2, 4 => Nullable<Int8>, 5 => Timestamptz, 6 => Bool,
);

read_query!(
    CatalogWide, "catalog_wide", CatalogWideRow,
    fixtures::catalog_wide_row,
    "SELECT film_id, title, description, release_date, latest_open_rental_id, rental_duration,
            rental_rate_cents, length, replacement_cost_cents, rating, last_update, is_available
         FROM fast_postgres_bench.catalog WHERE film_id BETWEEN 1 AND ",
    "::integer ORDER BY film_id",
    0 => Int4, 1 => Text, 2 => Text, 3 => Date, 4 => Nullable<Int8>, 5 => Int4,
    6 => Int4, 7 => Int2, 8 => Int4, 9 => Text, 10 => Timestamptz, 11 => Bool,
);

read_query!(
    WideText, "wide_text", WideTextRow,
    fixtures::wide_text_row,
    "SELECT description FROM fast_postgres_bench.wide_text WHERE film_id BETWEEN 1 AND ",
    "::integer ORDER BY film_id",
    0 => Text,
);
