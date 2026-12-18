//! Synchronous analysis runs on a blocking worker. Restore its previous state
//! even on early returns and capture the same token for scoped parser threads.
use std::cell::RefCell;
use tokio_util::sync::CancellationToken;
thread_local! {static CURRENT: RefCell<Option<CancellationToken>> = const {RefCell::new(None)};}
pub struct Scope(Option<CancellationToken>);
impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.replace(self.0.take());
    }
}
pub fn enter(token: CancellationToken) -> Scope {
    Scope(CURRENT.replace(Some(token)))
}
pub fn current() -> Option<CancellationToken> {
    CURRENT.with_borrow(Clone::clone)
}
pub fn requested() -> bool {
    CURRENT.with_borrow(|t| t.as_ref().is_some_and(CancellationToken::is_cancelled))
}
#[test]
fn worker_state_restored_after_cancellation() {
    let token = CancellationToken::new();
    {
        let _scope = enter(token.clone());
        token.cancel();
        assert!(requested());
    }
    assert!(!requested());
}
