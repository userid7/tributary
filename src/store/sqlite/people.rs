use rusqlite::{ErrorCode, OptionalExtension, Row, params};

use crate::domain::{Error, Result, SpaceId, UserId};
use crate::store::{AuditEvent, NewAuditEvent, NewSpace, NewUser, PeopleStore, Session, User};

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

    fn user(&mut self, id: UserId) -> Result<Option<User>> {
        self.conn
            .query_row(&format!("{USER_SELECT} WHERE id = ?1"), [id.0], read_user)
            .optional()
            .map_err(storage_err)
    }

    fn user_by_name(&mut self, username: &str) -> Result<Option<User>> {
        self.conn
            .query_row(
                &format!("{USER_SELECT} WHERE username = ?1"),
                [username],
                read_user,
            )
            .optional()
            .map_err(storage_err)
    }

    fn set_login_state(
        &mut self,
        id: UserId,
        failed_logins: i64,
        locked_until: Option<i64>,
    ) -> Result<()> {
        self.conn
            .execute(
                "UPDATE users SET failed_logins = ?2, locked_until = ?3 WHERE id = ?1",
                params![id.0, failed_logins, locked_until],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn set_deactivated(&mut self, id: UserId, at: Option<i64>) -> Result<()> {
        self.conn
            .execute(
                "UPDATE users SET deactivated_at = ?2 WHERE id = ?1",
                params![id.0, at],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn set_profile(&mut self, id: UserId, display_name: &str, email: Option<&str>) -> Result<()> {
        self.conn
            .execute(
                "UPDATE users SET display_name = ?2, email = ?3 WHERE id = ?1",
                params![id.0, display_name, email],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn set_password(&mut self, id: UserId, password_hash: &str, must_change: bool) -> Result<()> {
        self.conn
            .execute(
                "UPDATE users SET password_hash = ?2, must_change_password = ?3 WHERE id = ?1",
                params![id.0, password_hash, must_change as i64],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn delete_other_sessions(&mut self, user: UserId, keep: &[u8; 32]) -> Result<u64> {
        let n = self
            .conn
            .execute(
                "DELETE FROM sessions WHERE user_id = ?1 AND id_hash != ?2",
                params![user.0, &keep[..]],
            )
            .map_err(storage_err)?;
        Ok(n as u64)
    }

    fn create_session(&mut self, s: &Session) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO sessions (id_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
                params![&s.id_hash[..], s.user_id.0, s.created_at, s.expires_at],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn session(&mut self, id_hash: &[u8; 32]) -> Result<Option<Session>> {
        self.conn
            .query_row(
                "SELECT user_id, created_at, expires_at FROM sessions WHERE id_hash = ?1",
                [&id_hash[..]],
                |r| {
                    Ok(Session {
                        id_hash: *id_hash,
                        user_id: UserId(r.get(0)?),
                        created_at: r.get(1)?,
                        expires_at: r.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)
    }

    fn delete_session(&mut self, id_hash: &[u8; 32]) -> Result<()> {
        self.conn
            .execute("DELETE FROM sessions WHERE id_hash = ?1", [&id_hash[..]])
            .map_err(storage_err)?;
        Ok(())
    }

    fn audit(&mut self, e: &NewAuditEvent) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO audit_events (at, actor_id, actor_via, action, target_type, target_id, detail, ip)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    e.at,
                    e.actor_id.map(|u| u.0),
                    e.actor_via,
                    e.action,
                    e.target_type,
                    e.target_id,
                    e.detail,
                    e.ip,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn audit_events(&mut self, limit: u32) -> Result<Vec<AuditEvent>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, at, actor_id, actor_via, action, target_type, target_id, detail, ip
                 FROM audit_events ORDER BY id DESC LIMIT ?1",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([limit], |r| {
                Ok(AuditEvent {
                    id: r.get(0)?,
                    event: NewAuditEvent {
                        at: r.get(1)?,
                        actor_id: r.get::<_, Option<i64>>(2)?.map(UserId),
                        actor_via: r.get(3)?,
                        action: r.get(4)?,
                        target_type: r.get(5)?,
                        target_id: r.get(6)?,
                        detail: r.get(7)?,
                        ip: r.get(8)?,
                    },
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }
}

const USER_SELECT: &str = "SELECT id, username, display_name, email, password_hash, is_site_admin,
    failed_logins, locked_until, must_change_password, deactivated_at FROM users";

fn read_user(r: &Row<'_>) -> rusqlite::Result<User> {
    Ok(User {
        id: UserId(r.get(0)?),
        username: r.get(1)?,
        display_name: r.get(2)?,
        email: r.get(3)?,
        password_hash: r.get(4)?,
        is_site_admin: r.get::<_, i64>(5)? != 0,
        failed_logins: r.get(6)?,
        locked_until: r.get(7)?,
        must_change_password: r.get::<_, i64>(8)? != 0,
        deactivated_at: r.get(9)?,
    })
}

fn map_constraint(err: rusqlite::Error, msg: &'static str) -> Error {
    if let rusqlite::Error::SqliteFailure(ref sqlite_err, _) = err
        && sqlite_err.code == ErrorCode::ConstraintViolation
    {
        return Error::Invalid(msg);
    }
    storage_err(err)
}
