use super::*;
use crate::wire::tests::simple_query;

#[test]
fn committing_a_savepoint_encodes_a_release_for_its_scope() {
    let mut transaction = TransactionState::new();
    transaction.complete_begin(41, false);
    transaction.complete_begin(42, false);

    assert_eq!(
        transaction.finish_message(1, FinishCommand::ReleaseSavepoint),
        simple_query("RELEASE SAVEPOINT tp_42")
    );
}
