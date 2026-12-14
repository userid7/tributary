use rusqlite::{OptionalExtension, Row, params};

use crate::domain::spaces::Role;
use crate::domain::{Result, SpaceId, UserId};
use crate::store::{Member, Space, SpaceStore, SpaceView};

use super::{SqliteTx, storage_err};

fn parse_role(s: &str) -> Role {
    Role::parse(s).unwrap_or(Role::Viewer)
}

// rank: 3 admin, 2 editor, 1 viewer. ?1 user, ?2 site admin flag, ?3 key filter ('' for all).
const VISIBLE: &str = "SELECT id, key, name, description, created_at, rank FROM (
    SELECT s.id, s.key, s.name, s.description, s.created_at,
      CASE WHEN ?2 THEN 3 ELSE (
        SELECT MAX(CASE r.role WHEN 'admin' THEN 3 WHEN 'editor' THEN 2 ELSE 1 END)
        FROM space_roles r
        WHERE r.space_id = s.id AND (r.user_id = ?1 OR r.group_id IN (
          SELECT gm.group_id FROM group_members gm
          JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
          WHERE gm.user_id = ?1))
      ) END AS rank
    FROM spaces s WHERE s.deleted_at IS NULL AND (?3 = '' OR s.key = ?3)
  ) WHERE rank IS NOT NULL ORDER BY name COLLATE NOCASE, key";

fn read_view(r: &Row<'_>) -> rusqlite::Result<SpaceView> {
    let role = match r.get::<_, i64>(5)? {
        3 => Role::Admin,
        2 => Role::Editor,
        _ => Role::Viewer,
    };
    Ok(SpaceView {
        space: Space {
            id: SpaceId(r.get(0)?),
            key: r.get(1)?,
            name: r.get(2)?,
            description: r.get(3)?,
            created_at: r.get(4)?,
        },
        role,
    })
}

impl SpaceStore for SqliteTx<'_> {
    fn space_key_taken(&mut self, key: &str) -> Result<bool> {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM spaces WHERE key = ?1)",
                [key],
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn set_user_role(&mut self, space: SpaceId, user: UserId, role: Role) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO space_roles (space_id, user_id, role) VALUES (?1, ?2, ?3)
                 ON CONFLICT (space_id, user_id) WHERE user_id IS NOT NULL DO UPDATE SET role = ?3",
                params![space.0, user.0, role.as_str()],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn spaces_for(&mut self, user: UserId, site_admin: bool) -> Result<Vec<SpaceView>> {
        let mut stmt = self.conn.prepare(VISIBLE).map_err(storage_err)?;
        let rows = stmt
            .query_map(params![user.0, site_admin, ""], read_view)
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn space_for(
        &mut self,
        user: UserId,
        site_admin: bool,
        key: &str,
    ) -> Result<Option<SpaceView>> {
        if key.is_empty() {
            return Ok(None);
        }
        let mut stmt = self.conn.prepare(VISIBLE).map_err(storage_err)?;
        let mut rows = stmt
            .query_map(params![user.0, site_admin, key], read_view)
            .map_err(storage_err)?;
        rows.next().transpose().map_err(storage_err)
    }

    fn user_role(&mut self, space: SpaceId, user: UserId) -> Result<Option<Role>> {
        let role: Option<String> = self
            .conn
            .query_row(
                "SELECT role FROM space_roles WHERE space_id = ?1 AND user_id = ?2",
                params![space.0, user.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        Ok(role.as_deref().map(parse_role))
    }

    fn remove_user_role(&mut self, space: SpaceId, user: UserId) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "DELETE FROM space_roles WHERE space_id = ?1 AND user_id = ?2",
                params![space.0, user.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn update_space(&mut self, space: SpaceId, name: &str, description: &str) -> Result<()> {
        self.conn
            .execute(
                "UPDATE spaces SET name = ?2, description = ?3 WHERE id = ?1",
                params![space.0, name, description],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn space_admin_count(&mut self, space: SpaceId) -> Result<u32> {
        self.conn
            .query_row(
                "SELECT COUNT(*) FROM users u WHERE u.deactivated_at IS NULL AND (
                   EXISTS (SELECT 1 FROM space_roles r
                           WHERE r.space_id = ?1 AND r.user_id = u.id AND r.role = 'admin')
                   OR EXISTS (SELECT 1 FROM space_roles r
                              JOIN groups g ON g.id = r.group_id AND g.deleted_at IS NULL
                              JOIN group_members gm ON gm.group_id = g.id
                              WHERE r.space_id = ?1 AND r.role = 'admin' AND gm.user_id = u.id))",
                [space.0],
                |r| r.get(0),
            )
            .map_err(storage_err)
    }

    fn space_members(&mut self, space: SpaceId) -> Result<Vec<Member>> {
        let mut out: Vec<Member> = Vec::new();
        let slot = |out: &mut Vec<Member>, id: i64, username: String, display_name: String| {
            if let Some(i) = out.iter().position(|m| m.user_id.0 == id) {
                return i;
            }
            out.push(Member {
                user_id: UserId(id),
                username,
                display_name,
                direct: None,
                groups: Vec::new(),
                role: Role::Viewer,
            });
            out.len() - 1
        };
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.id, u.username, u.display_name, r.role FROM space_roles r
                 JOIN users u ON u.id = r.user_id
                 WHERE r.space_id = ?1 AND u.deactivated_at IS NULL",
            )
            .map_err(storage_err)?;
        let direct = stmt
            .query_map([space.0], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?))
            })
            .map_err(storage_err)?;
        for row in direct {
            let (id, username, name, role) = row.map_err(storage_err)?;
            let i = slot(&mut out, id, username, name);
            out[i].direct = Some(parse_role(&role));
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.id, u.username, u.display_name, g.name, r.role FROM space_roles r
                 JOIN groups g ON g.id = r.group_id AND g.deleted_at IS NULL
                 JOIN group_members gm ON gm.group_id = g.id
                 JOIN users u ON u.id = gm.user_id
                 WHERE r.space_id = ?1 AND u.deactivated_at IS NULL
                 ORDER BY g.name COLLATE NOCASE",
            )
            .map_err(storage_err)?;
        let via = stmt
            .query_map([space.0], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })
            .map_err(storage_err)?;
        for row in via {
            let (id, username, name, group, role) = row.map_err(storage_err)?;
            let i = slot(&mut out, id, username, name);
            out[i].groups.push((group, parse_role(&role)));
        }
        for m in &mut out {
            m.role = m
                .direct
                .into_iter()
                .chain(m.groups.iter().map(|g| g.1))
                .max()
                .unwrap_or(Role::Viewer);
        }
        out.sort_by(|a, b| a.username.cmp(&b.username));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::store::sqlite::migrate;

    // Groups and space deletion have no store methods yet (tickets 16 and 30), so the
    // SQL for them is checked with raw rows.
    #[test]
    fn group_roles_count_until_the_group_is_deleted_and_deleted_spaces_are_hidden() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO users (id, username, display_name, password_hash, created_at) VALUES (1,'bob','Bob','h',1);
             INSERT INTO spaces (id, key, name, created_at) VALUES (1,'eng','Eng',1),(2,'ops','Ops',1),(3,'old','Old',1);
             INSERT INTO groups (id, name, created_at) VALUES (1,'g',1);
             INSERT INTO group_members VALUES (1,1);
             INSERT INTO space_roles (space_id, user_id, role) VALUES (1,1,'viewer');
             INSERT INTO space_roles (space_id, group_id, role) VALUES (1,1,'admin'),(2,1,'viewer'),(3,1,'admin');
             UPDATE spaces SET deleted_at = 9 WHERE id = 3;",
        )
        .unwrap();
        let mut tx = SqliteTx { conn: &conn };
        let got = |tx: &mut SqliteTx<'_>| {
            tx.spaces_for(UserId(1), false)
                .unwrap()
                .into_iter()
                .map(|v| (v.space.key, v.role))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            got(&mut tx),
            [("eng".into(), Role::Admin), ("ops".into(), Role::Viewer)]
        );
        assert!(tx.space_for(UserId(1), true, "old").unwrap().is_none());
        assert!(tx.space_key_taken("old").unwrap());

        conn.execute("UPDATE groups SET deleted_at = 5", [])
            .unwrap();
        let mut tx = SqliteTx { conn: &conn };
        assert_eq!(got(&mut tx), [("eng".into(), Role::Viewer)]);
    }

    #[test]
    fn group_admin_counts_until_the_group_or_the_member_goes_away_and_members_show_groups() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO users (id, username, display_name, password_hash, created_at) VALUES (1,'bob','Bob','h',1),(2,'cy','Cy','h',1);
             INSERT INTO spaces (id, key, name, created_at) VALUES (1,'eng','Eng',1);
             INSERT INTO groups (id, name, created_at) VALUES (1,'Platform',1);
             INSERT INTO group_members VALUES (1,1),(1,2);
             INSERT INTO space_roles (space_id, user_id, role) VALUES (1,1,'viewer');
             INSERT INTO space_roles (space_id, group_id, role) VALUES (1,1,'admin');",
        )
        .unwrap();
        let mut tx = SqliteTx { conn: &conn };
        assert_eq!(tx.space_admin_count(SpaceId(1)).unwrap(), 2);
        let m = tx.space_members(SpaceId(1)).unwrap();
        assert_eq!(m[0].username, "bob");
        assert_eq!(m[0].direct, Some(Role::Viewer));
        assert_eq!(m[0].groups, [("Platform".to_string(), Role::Admin)]);
        assert_eq!(m[0].role, Role::Admin);
        assert_eq!(m[1].direct, None);

        conn.execute("UPDATE users SET deactivated_at = 3 WHERE id = 2", [])
            .unwrap();
        let mut tx = SqliteTx { conn: &conn };
        assert_eq!(tx.space_admin_count(SpaceId(1)).unwrap(), 1);
        conn.execute("UPDATE groups SET deleted_at = 5", [])
            .unwrap();
        let mut tx = SqliteTx { conn: &conn };
        assert_eq!(tx.space_admin_count(SpaceId(1)).unwrap(), 0);
        assert_eq!(tx.space_members(SpaceId(1)).unwrap().len(), 1);
    }
}
