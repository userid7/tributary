use rusqlite::{ErrorCode, params};

use crate::domain::{Error, Result, SpaceId, UserId};
use crate::store::{NewSpace, NewUser, PeopleStore};

use super::{SqliteTx, storage_err};

impl PeopleStore for SqliteTx<'_> {
    fn create_user(&mut self, u: &NewUser) -> Result<UserId> {
        self.conn
            .execute(
                "INSERT INTO users (username, display_name, password_hash, is_site_admin, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    u.username,
                    u.display_name,
                    u.password_hash,
                    u.is_site_admin as i64,
                    u.created_at,
                ],
            )
            .map_err(|e| map_constraint(e, "username taken"))?;
        Ok(UserId(self.conn.last_insert_rowid()))
    }

    fn create_space(&mut self, s: &NewSpace) -> Result<SpaceId> {
        self.conn
            .execute(
                "INSERT INTO spaces (key, name, created_at) VALUES (?1, ?2, ?3)",
                params![s.key, s.name, s.created_at],
            )
            .map_err(|e| map_constraint(e, "space key taken"))?;
        Ok(SpaceId(self.conn.last_insert_rowid()))
    }
}

fn map_constraint(err: rusqlite::Error, msg: &'static str) -> Error {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = err
        && sqlite_err.code == ErrorCode::ConstraintViolation
    {
        return Error::Invalid(msg);
    }
    storage_err(err)
}
