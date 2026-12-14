#[cfg(test)]
pub mod contract;
pub mod sqlite;

use crate::domain::{PageId, Result, SpaceId, UserId};

#[allow(dead_code)]
pub trait Tx: PageStore + PeopleStore {}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub id: PageId,
    pub space_id: SpaceId,
    pub parent_id: Option<PageId>,
    pub position: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub version: u32,
    pub created_by: UserId,
    pub created_at: i64,
    pub updated_by: UserId,
    pub updated_via: Option<String>,
    pub updated_at: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PageWrite {
    pub id: Option<PageId>,
    pub space_id: SpaceId,
    pub parent_id: Option<PageId>,
    pub position: i64,
    pub slug: String,
    pub title: String,
    pub body: String,
    pub base_version: Option<u32>,
    pub actor_id: UserId,
    pub via: Option<String>,
    pub summary: String,
    pub now: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    pub id: PageId,
    pub version: u32,
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode {
    pub id: PageId,
    pub parent_id: Option<PageId>,
    pub position: i64,
    pub slug: String,
    pub title: String,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct NewUser {
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub is_site_admin: bool,
    pub created_at: i64,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct NewSpace {
    pub key: String,
    pub name: String,
    pub created_at: i64,
}

#[allow(dead_code)]
pub trait PageStore {
    fn page(&mut self, id: PageId) -> Result<Option<Page>>;
    fn save_page(&mut self, w: &PageWrite) -> Result<Saved>;
    fn set_deleted(&mut self, id: PageId, by: Option<UserId>, at: i64) -> Result<()>;
    fn tree(&mut self, space: SpaceId) -> Result<Vec<TreeNode>>;
}

#[allow(dead_code)]
pub trait PeopleStore {
    fn create_user(&mut self, u: &NewUser) -> Result<UserId>;
    fn create_space(&mut self, s: &NewSpace) -> Result<SpaceId>;
}
