use rusqlite::{OptionalExtension, Row, params};

use crate::domain::spaces::Role;
use crate::domain::{GroupId, Result, SpaceId, UserId};
use crate::store::{Group, GroupMember, GroupStore, GroupSummary, NewGroup, Space, SpaceView};

use super::{SqliteTx, map_constraint, storage_err};

const GROUP_NAME_TAKEN: &str = "A group with that name already exists.";

fn read_group(r: &Row<'_>) -> rusqlite::Result<Group> {
    Ok(Group {
        id: GroupId(r.get(0)?),
        name: r.get(1)?,
        description: r.get(2)?,
        created_at: r.get(3)?,
    })
}

impl GroupStore for SqliteTx<'_> {
    fn create_group(&mut self, g: &NewGroup) -> Result<GroupId> {
        self.conn
            .execute(
                "INSERT INTO groups (name, description, created_at) VALUES (?1, ?2, ?3)",
                params![g.name, g.description, g.created_at],
            )
            .map_err(|e| map_constraint(e, GROUP_NAME_TAKEN))?;
        Ok(GroupId(self.conn.last_insert_rowid()))
    }

    fn group(&mut self, id: GroupId) -> Result<Option<Group>> {
        self.conn
            .query_row(
                "SELECT id, name, description, created_at FROM groups
                 WHERE id = ?1 AND deleted_at IS NULL",
                [id.0],
                read_group,
            )
            .optional()
            .map_err(storage_err)
    }

    fn group_by_name(&mut self, name: &str) -> Result<Option<Group>> {
        self.conn
            .query_row(
                "SELECT id, name, description, created_at FROM groups
                 WHERE name = ?1 COLLATE NOCASE AND deleted_at IS NULL",
                [name],
                read_group,
            )
            .optional()
            .map_err(storage_err)
    }

    fn list_groups(&mut self) -> Result<Vec<GroupSummary>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT g.id, g.name, g.description, g.created_at, COUNT(gm.user_id)
                 FROM groups g
                 LEFT JOIN group_members gm ON gm.group_id = g.id
                 WHERE g.deleted_at IS NULL
                 GROUP BY g.id
                 ORDER BY g.name COLLATE NOCASE, g.id",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([], |r| {
                let count: i64 = r.get(4)?;
                Ok(GroupSummary {
                    group: read_group(r)?,
                    member_count: count as u32,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn rename_group(&mut self, id: GroupId, name: &str) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE groups SET name = ?2 WHERE id = ?1 AND deleted_at IS NULL",
                params![id.0, name],
            )
            .map_err(|e| map_constraint(e, GROUP_NAME_TAKEN))?;
        Ok(n > 0)
    }

    fn soft_delete_group(&mut self, id: GroupId, at: i64) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "UPDATE groups SET deleted_at = ?2 WHERE id = ?1 AND deleted_at IS NULL",
                params![id.0, at],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn add_group_member(&mut self, group: GroupId, user: UserId) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "INSERT OR IGNORE INTO group_members (group_id, user_id) VALUES (?1, ?2)",
                params![group.0, user.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn remove_group_member(&mut self, group: GroupId, user: UserId) -> Result<bool> {
        let n = self
            .conn
            .execute(
                "DELETE FROM group_members WHERE group_id = ?1 AND user_id = ?2",
                params![group.0, user.0],
            )
            .map_err(storage_err)?;
        Ok(n > 0)
    }

    fn group_members(&mut self, group: GroupId) -> Result<Vec<GroupMember>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT u.id, u.username, u.display_name, u.deactivated_at
                 FROM group_members gm
                 JOIN users u ON u.id = gm.user_id
                 WHERE gm.group_id = ?1
                 ORDER BY u.username ASC",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([group.0], |r| {
                Ok(GroupMember {
                    user_id: UserId(r.get(0)?),
                    username: r.get(1)?,
                    display_name: r.get(2)?,
                    deactivated_at: r.get(3)?,
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }

    fn group_spaces(&mut self, group: GroupId) -> Result<Vec<SpaceView>> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.key, s.name, s.description, s.created_at, r.role
                 FROM space_roles r
                 JOIN spaces s ON s.id = r.space_id
                 WHERE r.group_id = ?1 AND s.deleted_at IS NULL
                 ORDER BY s.name COLLATE NOCASE, s.key",
            )
            .map_err(storage_err)?;
        let rows = stmt
            .query_map([group.0], |r| {
                let role_str: String = r.get(5)?;
                Ok(SpaceView {
                    space: Space {
                        id: SpaceId(r.get(0)?),
                        key: r.get(1)?,
                        name: r.get(2)?,
                        description: r.get(3)?,
                        created_at: r.get(4)?,
                    },
                    role: Role::parse(&role_str).unwrap_or(Role::Viewer),
                })
            })
            .map_err(storage_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(storage_err)
    }
}
