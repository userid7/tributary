use rusqlite::{OptionalExtension, Row, params};

use crate::domain::{Error, Result, SpaceId, UserId};
use crate::store::{
    ApiToken, AuditEntry, AuditEvent, AuditQuery, NewAuditEvent, NewSpace, NewUser, PeopleStore,
    Person, Session, User, UserGroup, UserQuery, UserStatusFilter, UserSummary, WelcomeLink,
};

use super::{SqliteTx, map_constraint, storage_err};

const TOKEN_COLS: &str = "SELECT id, user_id, name, created_at, last_used_at, revoked_at, client_last_seen FROM api_tokens";

fn token_row(r: &Row) -> rusqlite::Result<ApiToken> {
    Ok(ApiToken {
        id: r.get(0)?,
        user_id: UserId(r.get(1)?),
        name: r.get(2)?,
        created_at: r.get(3)?,
        last_used_at: r.get(4)?,
        revoked_at: r.get(5)?,
        client_last_seen: r.get(6)?,
    })
}

impl PeopleStore for SqliteTx<'_> {
    fn create_user(&mut self, u: &NewUser) -> Result<UserId> {
        self.conn
            .execute(
                "INSERT INTO users (username, display_name, password_hash, is_site_admin, must_change_password, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    u.username,
                    u.display_name,
                    u.password_hash,
                    u.is_site_admin as i64,
                    u.must_change_password as i64,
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

    fn users_by_names(&mut self, usernames: &[String]) -> Result<Vec<User>> {
        if usernames.is_empty() {
            return Ok(Vec::new());
        }
        let list = serde_json::to_string(usernames).map_err(|e| Error::Storage(Box::new(e)))?;
        let mut stmt = self
            .conn
            .prepare(&format!(
                "{USER_SELECT} WHERE username IN (SELECT value FROM json_each(?1))"
            ))
            .map_err(storage_err)?;
        let rows = stmt.query_map([list], read_user).map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn list_users(&mut self, q: &UserQuery) -> Result<Vec<UserSummary>> {
        let search = q
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(like_pattern);
        let status = match q.status {
            UserStatusFilter::All => 0_i64,
            UserStatusFilter::Active => 1,
            UserStatusFilter::Deactivated => 2,
        };
        let sql = format!(
            "{USER_SUMMARY_SELECT}
             WHERE (?1 IS NULL OR u.username LIKE ?1 ESCAPE '\\' OR u.display_name LIKE ?1 ESCAPE '\\')
               AND (?2 = 0 OR (?2 = 1 AND u.deactivated_at IS NULL) OR (?2 = 2 AND u.deactivated_at IS NOT NULL))
               AND (?3 IS NULL OR u.username > ?3)
             ORDER BY u.username ASC
             LIMIT ?4"
        );
        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let rows = stmt
            .query_map(
                params![search, status, q.after_username, q.limit as i64],
                read_user_summary,
            )
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn search_people(&mut self, query: Option<&str>, limit: u32) -> Result<Vec<Person>> {
        let contains = query
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(like_pattern);
        // "%text%" without its leading "%" is the "starts with" pattern.
        let prefix = contains.as_deref().map(|c| c[1..].to_string());
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.username, u.display_name FROM users u
                 WHERE u.deactivated_at IS NULL
                   AND (?1 IS NULL OR u.username LIKE ?1 ESCAPE '\\' OR u.display_name LIKE ?1 ESCAPE '\\')
                 ORDER BY (?2 IS NOT NULL AND (u.username LIKE ?2 ESCAPE '\\' OR u.display_name LIKE ?2 ESCAPE '\\')) DESC,
                          u.username ASC
                 LIMIT ?3",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![contains, prefix, limit], |r| {
                Ok(Person {
                    username: r.get(0)?,
                    display_name: r.get(1)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn user_summary_by_name(&mut self, username: &str) -> Result<Option<UserSummary>> {
        self.conn
            .query_row(
                &format!("{USER_SUMMARY_SELECT} WHERE u.username = ?1"),
                [username],
                read_user_summary,
            )
            .optional()
            .map_err(storage_err)
    }

    fn user_groups(&mut self, user: UserId) -> Result<Vec<UserGroup>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT g.id, g.name
                 FROM groups g
                 JOIN group_members gm ON gm.group_id = g.id
                 WHERE gm.user_id = ?1 AND g.deleted_at IS NULL
                 ORDER BY g.name COLLATE NOCASE, g.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([user.0], |r| {
                Ok(UserGroup {
                    id: r.get(0)?,
                    name: r.get(1)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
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

    fn set_site_admin(&mut self, id: UserId, is_site_admin: bool) -> Result<()> {
        self.conn
            .execute(
                "UPDATE users SET is_site_admin = ?2 WHERE id = ?1",
                params![id.0, is_site_admin as i64],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn active_site_admin_count(&mut self) -> Result<u64> {
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM users WHERE is_site_admin = 1 AND deactivated_at IS NULL",
                [],
                |r| r.get(0),
            )
            .map_err(storage_err)?;
        Ok(count as u64)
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

    fn delete_sessions(&mut self, user: UserId) -> Result<u64> {
        let n = self
            .conn
            .execute("DELETE FROM sessions WHERE user_id = ?1", [user.0])
            .map_err(storage_err)?;
        Ok(n as u64)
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

    fn create_token(
        &mut self,
        user: UserId,
        name: &str,
        hash: &[u8; 32],
        now: i64,
    ) -> Result<ApiToken> {
        self.conn
            .execute(
                "INSERT INTO api_tokens (hash, user_id, name, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![&hash[..], user.0, name, now],
            )
            .map_err(storage_err)?;
        Ok(ApiToken {
            id: self.conn.last_insert_rowid(),
            user_id: user,
            name: name.into(),
            created_at: now,
            last_used_at: None,
            revoked_at: None,
            client_last_seen: None,
        })
    }

    fn live_tokens(&mut self, user: UserId) -> Result<Vec<ApiToken>> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "{TOKEN_COLS} WHERE user_id = ?1 AND revoked_at IS NULL ORDER BY id DESC"
            ))
            .map_err(storage_err)?;
        stmt.query_map([user.0], token_row)
            .map_err(storage_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn token_by_hash(&mut self, hash: &[u8; 32]) -> Result<Option<ApiToken>> {
        self.conn
            .query_row(
                &format!("{TOKEN_COLS} WHERE hash = ?1"),
                [&hash[..]],
                token_row,
            )
            .optional()
            .map_err(storage_err)
    }

    fn token(&mut self, id: i64) -> Result<Option<ApiToken>> {
        self.conn
            .query_row(&format!("{TOKEN_COLS} WHERE id = ?1"), [id], token_row)
            .optional()
            .map_err(storage_err)
    }

    fn revoke_token(&mut self, id: i64, now: i64) -> Result<()> {
        self.conn
            .execute(
                "UPDATE api_tokens SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
                params![id, now],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn touch_token(&mut self, id: i64, now: i64) -> Result<()> {
        self.conn
            .execute(
                "UPDATE api_tokens SET last_used_at = ?2 WHERE id = ?1",
                params![id, now],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn set_token_client(&mut self, id: i64, client: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE api_tokens SET client_last_seen = ?2 WHERE id = ?1",
                params![id, client],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn replace_welcome_link(
        &mut self,
        user: UserId,
        hash: &[u8; 32],
        now: i64,
        expires_at: i64,
    ) -> Result<()> {
        self.conn
            .execute(
                "DELETE FROM welcome_links WHERE user_id = ?1 AND used_at IS NULL",
                [user.0],
            )
            .map_err(storage_err)?;
        self.conn
            .execute(
                "INSERT INTO welcome_links (token_hash, user_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
                params![&hash[..], user.0, now, expires_at],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn welcome_link(&mut self, hash: &[u8; 32]) -> Result<Option<WelcomeLink>> {
        self.conn
            .query_row(
                "SELECT id, user_id, created_at, expires_at, used_at FROM welcome_links WHERE token_hash = ?1",
                [&hash[..]],
                |r| {
                    Ok(WelcomeLink {
                        id: r.get(0)?,
                        user_id: UserId(r.get(1)?),
                        created_at: r.get(2)?,
                        expires_at: r.get(3)?,
                        used_at: r.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)
    }

    fn use_welcome_link(&mut self, id: i64, now: i64) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE welcome_links SET used_at = ?2 WHERE id = ?1 AND used_at IS NULL",
                params![id, now],
            )
            .map_err(storage_err)?;
        Ok(n == 1)
    }

    fn audit(&mut self, e: &NewAuditEvent) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO audit_events (at, actor_id, actor_via, action, target_type, target_id, detail, ip, space_id, actor_client)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    e.at,
                    e.actor_id.map(|u| u.0),
                    e.actor_via,
                    e.action,
                    e.target_type,
                    e.target_id,
                    e.detail,
                    e.ip,
                    e.space_id.map(|s| s.0),
                    e.actor_client,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn audit_events(&mut self, limit: u32) -> Result<Vec<AuditEvent>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, at, actor_id, actor_via, action, target_type, target_id, detail, ip, space_id, actor_client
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
                        space_id: r.get::<_, Option<i64>>(9)?.map(SpaceId),
                        actor_client: r.get(10)?,
                    },
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn query_audit(&mut self, q: &AuditQuery) -> Result<Vec<AuditEntry>> {
        let (sql, params) = build_audit_query(q);
        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params), read_audit_entry)
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn space_id_by_key(&mut self, key: &str) -> Result<Option<SpaceId>> {
        self.conn
            .query_row("SELECT id FROM spaces WHERE key = ?1", [key], |r| {
                Ok(SpaceId(r.get(0)?))
            })
            .optional()
            .map_err(storage_err)
    }
}

const USER_SELECT: &str = "SELECT id, username, display_name, email, password_hash, is_site_admin,
    failed_logins, locked_until, must_change_password, deactivated_at FROM users";

const USER_SUMMARY_SELECT: &str =
    "SELECT u.id, u.username, u.display_name, u.email, u.is_site_admin,
    u.must_change_password, u.created_at, u.deactivated_at,
    (SELECT MAX(a.at) FROM audit_events a WHERE a.actor_id = u.id AND a.action = 'auth.login')
    FROM users u";

fn prefix_like_pattern(prefix: &str) -> String {
    let mut out = String::with_capacity(prefix.len() + 2);
    for ch in prefix.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push_str(".%");
    out
}

fn build_audit_query(q: &AuditQuery) -> (String, Vec<rusqlite::types::Value>) {
    let mut clauses = Vec::new();
    let mut params: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(space_id) = q.space_id {
        params.push(space_id.0.into());
        clauses.push(format!("a.space_id = ?{}", params.len()));
    }
    if let Some(actor_id) = q.actor_id {
        params.push(actor_id.0.into());
        clauses.push(format!("a.actor_id = ?{}", params.len()));
    }
    if let Some(ref via) = q.actor_via {
        params.push(via.clone().into());
        clauses.push(format!("a.actor_via = ?{}", params.len()));
    }
    if let Some(from) = q.from {
        params.push(from.into());
        clauses.push(format!("a.at >= ?{}", params.len()));
    }
    if let Some(to) = q.to {
        params.push(to.into());
        clauses.push(format!("a.at <= ?{}", params.len()));
    }
    if let Some(ref action) = q.action {
        let trimmed = action.trim();
        if !trimmed.is_empty() {
            if let Some(prefix) = trimmed
                .strip_suffix(".*")
                .or_else(|| trimmed.strip_suffix('.'))
            {
                if !prefix.is_empty() {
                    params.push(prefix_like_pattern(prefix).into());
                    clauses.push(format!("a.action LIKE ?{} ESCAPE '\\'", params.len()));
                }
            } else {
                let i1 = params.len() + 1;
                let i2 = params.len() + 2;
                params.push(trimmed.to_string().into());
                params.push(prefix_like_pattern(trimmed).into());
                clauses.push(format!(
                    "(a.action = ?{i1} OR a.action LIKE ?{i2} ESCAPE '\\')"
                ));
            }
        }
    }
    if let Some(before_id) = q.before_id {
        params.push(before_id.into());
        clauses.push(format!("a.id < ?{}", params.len()));
    }
    let where_sql = if clauses.is_empty() {
        String::new()
    } else {
        format!("WHERE {}", clauses.join(" AND "))
    };
    let limit_idx = params.len() + 1;
    params.push((q.limit as i64).into());
    let sql = format!(
        "SELECT a.id, a.at, a.actor_id, a.actor_via, a.action, a.target_type, a.target_id, a.detail, a.ip, a.space_id,
                u.username, u.display_name, s.key, s.name,
                CASE a.target_type
                    WHEN 'user' THEN tu.username
                    WHEN 'space' THEN ts.key
                    WHEN 'group' THEN tg.name
                    WHEN 'page' THEN tp.title
                    WHEN 'token' THEN tt.name
                    ELSE NULL
                END AS target_label,
                a.actor_client
         FROM audit_events a
         LEFT JOIN users u ON u.id = a.actor_id
         LEFT JOIN spaces s ON s.id = a.space_id
         LEFT JOIN users tu ON a.target_type = 'user' AND tu.id = a.target_id
         LEFT JOIN spaces ts ON a.target_type = 'space' AND ts.id = a.target_id
         LEFT JOIN groups tg ON a.target_type = 'group' AND tg.id = a.target_id
         LEFT JOIN pages tp ON a.target_type = 'page' AND tp.id = a.target_id
         LEFT JOIN api_tokens tt ON a.target_type = 'token' AND tt.id = a.target_id
         {where_sql}
         ORDER BY a.id DESC
         LIMIT ?{limit_idx}"
    );
    (sql, params)
}

fn read_audit_entry(r: &Row<'_>) -> rusqlite::Result<AuditEntry> {
    Ok(AuditEntry {
        event: AuditEvent {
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
                space_id: r.get::<_, Option<i64>>(9)?.map(SpaceId),
                actor_client: r.get(15)?,
            },
        },
        actor_username: r.get(10)?,
        actor_display_name: r.get(11)?,
        space_key: r.get(12)?,
        space_name: r.get(13)?,
        target_label: r.get(14)?,
    })
}

fn like_pattern(query: &str) -> String {
    let mut out = String::with_capacity(query.len() + 2);
    out.push('%');
    for ch in query.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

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

fn read_user_summary(r: &Row<'_>) -> rusqlite::Result<UserSummary> {
    Ok(UserSummary {
        id: UserId(r.get(0)?),
        username: r.get(1)?,
        display_name: r.get(2)?,
        email: r.get(3)?,
        is_site_admin: r.get::<_, i64>(4)? != 0,
        must_change_password: r.get::<_, i64>(5)? != 0,
        created_at: r.get(6)?,
        deactivated_at: r.get(7)?,
        last_login_at: r.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::domain::GroupId;
    use crate::store::sqlite::migrate;
    use crate::store::{GroupStore, NewGroup};

    #[test]
    fn user_groups_returns_live_groups_ordered_by_name() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();
        let mut tx = SqliteTx {
            conn: &conn,
            tree_dirty: false,
        };
        let alice = tx
            .create_user(&NewUser {
                username: "alice".into(),
                display_name: "Alice".into(),
                password_hash: "h".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 1,
            })
            .unwrap();
        let new_g = |name: &str| NewGroup {
            name: name.into(),
            description: String::new(),
            created_at: 1,
        };
        let p = tx.create_group(&new_g("Platform")).unwrap();
        let b = tx.create_group(&new_g("backend")).unwrap();
        let old = tx.create_group(&new_g("Old")).unwrap();
        for g in [p, b, old] {
            tx.add_group_member(g, alice).unwrap();
        }
        tx.soft_delete_group(old, 50).unwrap();
        let groups = tx.user_groups(alice).unwrap();
        let names: Vec<_> = groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["backend", "Platform"]);
        let _ = GroupId(0);
    }

    #[test]
    fn audit_query_uses_existing_indexes() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();

        let plan = |q: AuditQuery| -> String {
            let (sql, params) = build_audit_query(&q);
            let explain = format!("EXPLAIN QUERY PLAN {sql}");
            let mut stmt = conn.prepare(&explain).unwrap();
            let rows = stmt
                .query_map(rusqlite::params_from_iter(params), |r| {
                    r.get::<_, String>(3)
                })
                .unwrap();
            rows.map(|r| r.unwrap()).collect::<Vec<_>>().join(" | ")
        };

        assert!(
            plan(AuditQuery {
                space_id: Some(SpaceId(1)),
                from: Some(100),
                limit: 50,
                ..Default::default()
            })
            .contains("audit_space")
        );

        assert!(
            plan(AuditQuery {
                actor_id: Some(UserId(1)),
                from: Some(100),
                limit: 50,
                ..Default::default()
            })
            .contains("audit_actor")
        );

        assert!(
            plan(AuditQuery {
                from: Some(100),
                to: Some(200),
                limit: 50,
                ..Default::default()
            })
            .contains("audit_at")
        );
    }
}
