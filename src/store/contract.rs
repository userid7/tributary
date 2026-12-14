use crate::store::sqlite::Db;

pub fn run(open: impl Fn() -> Db) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build tokio runtime");

    rt.block_on(async {
        migrate_twice_is_noop(&open).await;
    });
}

async fn migrate_twice_is_noop(open: &impl Fn() -> Db) {
    let db = open();
    db.migrate().expect("first migrate");
    db.migrate().expect("second migrate");
}
