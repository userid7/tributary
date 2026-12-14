use rusqlite::{Row, params};

use crate::domain::spaces::Role;
use crate::domain::{Result, SpaceId, UserId};
use crate::store::{Space, SpaceStore, SpaceView};

use super::{SqliteTx, storage_err};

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
}
