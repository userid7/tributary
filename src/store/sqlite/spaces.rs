use rusqlite::{OptionalExtension, Row, params};

use crate::domain::spaces::Role;
use crate::domain::{Error, GroupId, Result, SpaceId, UserId};
use crate::store::{
    DeletedSpace, Member, MentionTarget, RestoredSpace, Space, SpaceGroup, SpacePerson, SpaceStore,
    SpaceView,
};

use super::{SqliteTx, storage_err};

fn prefix_like_pattern(query: &str) -> String {
    let mut out = String::with_capacity(query.len() + 1);
    for ch in query.chars() {
        if matches!(ch, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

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

    fn set_group_role(&mut self, space: SpaceId, group: GroupId, role: Role) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO space_roles (space_id, group_id, role) VALUES (?1, ?2, ?3)
                 ON CONFLICT (space_id, group_id) WHERE group_id IS NOT NULL DO UPDATE SET role = ?3",
                params![space.0, group.0, role.as_str()],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn group_role(&mut self, space: SpaceId, group: GroupId) -> Result<Option<Role>> {
        let role: Option<String> = self
            .conn
            .query_row(
                "SELECT role FROM space_roles WHERE space_id = ?1 AND group_id = ?2",
                params![space.0, group.0],
                |r| r.get(0),
            )
            .optional()
            .map_err(storage_err)?;
        Ok(role.as_deref().map(parse_role))
    }

    fn remove_group_role(&mut self, space: SpaceId, group: GroupId) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "DELETE FROM space_roles WHERE space_id = ?1 AND group_id = ?2",
                params![space.0, group.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn space_groups(&mut self, space: SpaceId) -> Result<Vec<SpaceGroup>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT g.id, g.name, g.description, r.role,
                        (SELECT COUNT(*) FROM group_members gm WHERE gm.group_id = g.id)
                 FROM space_roles r
                 JOIN groups g ON g.id = r.group_id AND g.deleted_at IS NULL
                 WHERE r.space_id = ?1
                 ORDER BY g.name COLLATE NOCASE, g.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([space.0], |r| {
                let role_str: String = r.get(3)?;
                let count: i64 = r.get(4)?;
                Ok(SpaceGroup {
                    group_id: GroupId(r.get(0)?),
                    name: r.get(1)?,
                    description: r.get(2)?,
                    role: parse_role(&role_str),
                    member_count: count as u32,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn soft_delete_space(&mut self, space: SpaceId, by: UserId, at: i64) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE spaces SET deleted_at = ?2, deleted_by = ?3
                 WHERE id = ?1 AND deleted_at IS NULL",
                params![space.0, at, by.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn list_deleted_spaces(&mut self) -> Result<Vec<DeletedSpace>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.key, s.name, s.description, s.created_at, s.deleted_at,
                        s.deleted_by, u.display_name,
                        (SELECT COUNT(*) FROM pages p
                         WHERE p.space_id = s.id AND p.deleted_at IS NULL) AS page_count
                 FROM spaces s
                 LEFT JOIN users u ON u.id = s.deleted_by
                 WHERE s.deleted_at IS NOT NULL
                 ORDER BY s.deleted_at DESC, s.id DESC",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DeletedSpace {
                    id: SpaceId(r.get(0)?),
                    key: r.get(1)?,
                    name: r.get(2)?,
                    description: r.get(3)?,
                    created_at: r.get(4)?,
                    deleted_at: r.get(5)?,
                    deleted_by: r.get::<_, Option<i64>>(6)?.map(UserId),
                    deleted_by_name: r.get(7)?,
                    page_count: r.get::<_, u32>(8)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn restore_space(&mut self, key: &str) -> Result<Option<RestoredSpace>> {
        let found = self
            .conn
            .query_row(
                "SELECT id, key, name, description, created_at, deleted_at
                 FROM spaces WHERE key = ?1 AND deleted_at IS NOT NULL",
                [key],
                |r| {
                    Ok(RestoredSpace {
                        space: Space {
                            id: SpaceId(r.get(0)?),
                            key: r.get(1)?,
                            name: r.get(2)?,
                            description: r.get(3)?,
                            created_at: r.get(4)?,
                        },
                        deleted_at: r.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(storage_err)?;
        let Some(restored) = found else {
            return Ok(None);
        };
        let n = self
            .conn
            .execute(
                "UPDATE spaces SET deleted_at = NULL, deleted_by = NULL
                 WHERE id = ?1 AND deleted_at IS NOT NULL",
                [restored.space.id.0],
            )
            .map_err(storage_err)?;
        Ok((n > 0).then_some(restored))
    }

    fn space_mention_targets(
        &mut self,
        space: SpaceId,
        usernames: &[String],
    ) -> Result<Vec<MentionTarget>> {
        if usernames.is_empty() {
            return Ok(Vec::new());
        }
        let list = serde_json::to_string(usernames).map_err(|e| Error::Storage(Box::new(e)))?;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.id, u.username,
                        (u.deactivated_at IS NULL AND (
                          u.is_site_admin = 1 OR EXISTS (
                            SELECT 1 FROM space_roles r
                            WHERE r.space_id = ?1 AND (
                              r.user_id = u.id
                              OR r.group_id IN (
                                SELECT gm.group_id FROM group_members gm
                                JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
                                WHERE gm.user_id = u.id
                              )
                            )
                          )
                        )) AS can_see
                 FROM users u
                 WHERE u.username IN (SELECT value FROM json_each(?2))",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![space.0, list], |r| {
                Ok(MentionTarget {
                    user_id: UserId(r.get(0)?),
                    username: r.get(1)?,
                    can_see: r.get::<_, i64>(2)? != 0,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn space_people(
        &mut self,
        space: SpaceId,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<SpacePerson>> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let pattern = query
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(prefix_like_pattern);
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.username, u.display_name,
                        (u.is_site_admin = 1 OR EXISTS (
                          SELECT 1 FROM space_roles r
                          WHERE r.space_id = ?1 AND (
                            r.user_id = u.id
                            OR r.group_id IN (
                              SELECT gm.group_id FROM group_members gm
                              JOIN groups g ON g.id = gm.group_id AND g.deleted_at IS NULL
                              WHERE gm.user_id = u.id
                            )
                          )
                        )) AS can_see
                 FROM users u
                 WHERE u.deactivated_at IS NULL
                   AND (?2 IS NULL OR u.username LIKE ?2 ESCAPE '\\' OR u.display_name LIKE ?2 ESCAPE '\\')
                 ORDER BY can_see DESC, u.username ASC
                 LIMIT ?3",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map(params![space.0, pattern, i64::from(limit)], |r| {
                Ok(SpacePerson {
                    username: r.get(0)?,
                    display_name: r.get(1)?,
                    can_see: r.get::<_, i64>(2)? != 0,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::*;
    use crate::store::sqlite::migrate;
    use crate::store::{GroupStore, NewGroup, NewSpace, NewUser, PeopleStore};

    #[test]
    fn group_roles_count_until_the_group_is_deleted_and_deleted_spaces_are_hidden() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();
        let mut tx = SqliteTx {
            conn: &conn,
            tree_dirty: false,
        };
        let bob = tx
            .create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "h".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 1,
            })
            .unwrap();
        let eng = tx
            .create_space(&NewSpace {
                key: "eng".into(),
                name: "Eng".into(),
                created_at: 1,
            })
            .unwrap();
        let ops = tx
            .create_space(&NewSpace {
                key: "ops".into(),
                name: "Ops".into(),
                created_at: 1,
            })
            .unwrap();
        let old = tx
            .create_space(&NewSpace {
                key: "old".into(),
                name: "Old".into(),
                created_at: 1,
            })
            .unwrap();
        let g = tx
            .create_group(&NewGroup {
                name: "g".into(),
                description: String::new(),
                created_at: 1,
            })
            .unwrap();
        tx.add_group_member(g, bob).unwrap();
        tx.set_user_role(eng, bob, Role::Viewer).unwrap();
        tx.set_group_role(eng, g, Role::Admin).unwrap();
        tx.set_group_role(ops, g, Role::Viewer).unwrap();
        tx.set_group_role(old, g, Role::Admin).unwrap();
        tx.soft_delete_space(old, bob, 9).unwrap();
        let got = |tx: &mut SqliteTx<'_>| {
            tx.spaces_for(bob, false)
                .unwrap()
                .into_iter()
                .map(|v| (v.space.key, v.role))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            got(&mut tx),
            [("eng".into(), Role::Admin), ("ops".into(), Role::Viewer)]
        );
        assert!(tx.space_for(bob, true, "old").unwrap().is_none());
        assert!(tx.space_key_taken("old").unwrap());

        tx.soft_delete_group(g, 5).unwrap();
        assert_eq!(got(&mut tx), [("eng".into(), Role::Viewer)]);
    }

    #[test]
    fn group_admin_counts_until_the_group_or_the_member_goes_away_and_members_show_groups() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
        migrate::apply(&mut conn).unwrap();
        let mut tx = SqliteTx {
            conn: &conn,
            tree_dirty: false,
        };
        let bob = tx
            .create_user(&NewUser {
                username: "bob".into(),
                display_name: "Bob".into(),
                password_hash: "h".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 1,
            })
            .unwrap();
        let cy = tx
            .create_user(&NewUser {
                username: "cy".into(),
                display_name: "Cy".into(),
                password_hash: "h".into(),
                is_site_admin: false,
                must_change_password: false,
                created_at: 1,
            })
            .unwrap();
        let eng = tx
            .create_space(&NewSpace {
                key: "eng".into(),
                name: "Eng".into(),
                created_at: 1,
            })
            .unwrap();
        let g = tx
            .create_group(&NewGroup {
                name: "Platform".into(),
                description: String::new(),
                created_at: 1,
            })
            .unwrap();
        tx.add_group_member(g, bob).unwrap();
        tx.add_group_member(g, cy).unwrap();
        tx.set_user_role(eng, bob, Role::Viewer).unwrap();
        tx.set_group_role(eng, g, Role::Admin).unwrap();
        assert_eq!(tx.space_admin_count(eng).unwrap(), 2);
        let m = tx.space_members(eng).unwrap();
        assert_eq!(m[0].username, "bob");
        assert_eq!(m[0].direct, Some(Role::Viewer));
        assert_eq!(m[0].groups, [("Platform".to_string(), Role::Admin)]);
        assert_eq!(m[0].role, Role::Admin);
        assert_eq!(m[1].direct, None);

        tx.set_deactivated(cy, Some(3)).unwrap();
        assert_eq!(tx.space_admin_count(eng).unwrap(), 1);
        tx.soft_delete_group(g, 5).unwrap();
        assert_eq!(tx.space_admin_count(eng).unwrap(), 0);
        assert_eq!(tx.space_members(eng).unwrap().len(), 1);
    }
}
