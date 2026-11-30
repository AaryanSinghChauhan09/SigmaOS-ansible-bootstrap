#![forbid(unsafe_code)]
//! SigmaOS Ansible Bootstrap: declarative host configuration management.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BootstrapError {
    #[error("playbook not found: {0}")]
    PlaybookNotFound(String),
    #[error("invalid playbook: {0}")]
    InvalidPlaybook(String),
    #[error("host not found: {0}")]
    HostNotFound(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum PlaybookStatus {
    #[default]
    Draft,
    Ready,
    Applied,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybookTask {
    pub name: String,
    pub module: String,
    pub args: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playbook {
    pub id: String,
    pub name: String,
    pub hosts: Vec<String>,
    pub tasks: Vec<PlaybookTask>,
    #[serde(default)]
    pub status: PlaybookStatus,
}

impl Playbook {
    pub fn new(id: &str, name: &str, hosts: Vec<String>) -> Result<Self, BootstrapError> {
        if id.is_empty() || name.is_empty() {
            return Err(BootstrapError::InvalidPlaybook(
                "id and name cannot be empty".into(),
            ));
        }
        if hosts.is_empty() {
            return Err(BootstrapError::InvalidPlaybook(
                "at least one host is required".into(),
            ));
        }
        Ok(Self {
            id: id.into(),
            name: name.into(),
            hosts,
            tasks: vec![],
            status: PlaybookStatus::Draft,
        })
    }

    pub fn add_task(&mut self, task: PlaybookTask) -> Result<(), BootstrapError> {
        if task.name.is_empty() || task.module.is_empty() {
            return Err(BootstrapError::InvalidPlaybook(
                "task name and module cannot be empty".into(),
            ));
        }
        self.tasks.push(task);
        if self.tasks.len() == 1 {
            self.status = PlaybookStatus::Ready;
        }
        Ok(())
    }

    pub fn mark_applied(&mut self) {
        self.status = PlaybookStatus::Applied;
    }

    pub fn mark_failed(&mut self) {
        self.status = PlaybookStatus::Failed;
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.status, PlaybookStatus::Ready | PlaybookStatus::Applied)
    }
}

#[derive(Debug, Default)]
pub struct Inventory {
    pub hosts: BTreeMap<String, HostEntry>,
}

#[derive(Debug, Clone)]
pub struct HostEntry {
    pub address: String,
    pub user: String,
    pub port: u16,
}

impl HostEntry {
    pub fn new(address: &str, user: &str) -> Self {
        Self {
            address: address.into(),
            user: user.into(),
            port: 22,
        }
    }

    pub fn ssh_target(&self) -> String {
        format!("{}@{}:{}", self.user, self.address, self.port)
    }
}

impl Inventory {
    pub fn add_host(&mut self, name: &str, entry: HostEntry) -> Result<(), BootstrapError> {
        if name.is_empty() || entry.address.is_empty() {
            return Err(BootstrapError::InvalidPlaybook(
                "host name and address cannot be empty".into(),
            ));
        }
        self.hosts.insert(name.into(), entry);
        Ok(())
    }

    pub fn get_host(&self, name: &str) -> Result<&HostEntry, BootstrapError> {
        self.hosts
            .get(name)
            .ok_or_else(|| BootstrapError::HostNotFound(name.into()))
    }

    pub fn resolve(&self, pattern: &str) -> Vec<&str> {
        if pattern == "all" {
            return self.hosts.keys().map(String::as_str).collect();
        }
        self.hosts
            .keys()
            .filter(|k| k.starts_with(pattern))
            .map(String::as_str)
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct BootstrapManager {
    pub playbooks: BTreeMap<String, Playbook>,
    pub inventory: Inventory,
}

impl BootstrapManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_playbook(&mut self, p: Playbook) -> Result<(), BootstrapError> {
        if self.playbooks.contains_key(&p.id) {
            return Err(BootstrapError::InvalidPlaybook(format!(
                "duplicate playbook id: {}",
                p.id
            )));
        }
        self.playbooks.insert(p.id.clone(), p);
        Ok(())
    }

    pub fn get_playbook(&self, id: &str) -> Result<&Playbook, BootstrapError> {
        self.playbooks
            .get(id)
            .ok_or_else(|| BootstrapError::PlaybookNotFound(id.into()))
    }

    pub fn get_playbook_mut(&mut self, id: &str) -> Result<&mut Playbook, BootstrapError> {
        self.playbooks
            .get_mut(id)
            .ok_or_else(|| BootstrapError::PlaybookNotFound(id.into()))
    }

    pub fn validate(&self, id: &str) -> Result<(), BootstrapError> {
        let p = self.get_playbook(id)?;
        for host in &p.hosts {
            self.inventory.get_host(host)?;
        }
        if p.tasks.is_empty() {
            return Err(BootstrapError::InvalidPlaybook(
                "playbook has no tasks".into(),
            ));
        }
        Ok(())
    }

    pub fn state_dir() -> PathBuf {
        let base = std::env::var("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let mut p = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
                p.push(".local/state");
                p
            });
        base.join("sigmaos/ansible-bootstrap")
    }

    pub fn save(&self) -> Result<(), BootstrapError> {
        let dir = Self::state_dir();
        fs::create_dir_all(&dir)?;
        let path = dir.join("state.json");
        let data = serde_json::to_string_pretty(&State {
            playbooks: self.playbooks.values().cloned().collect(),
        })?;
        fs::write(path, data)?;
        Ok(())
    }

    pub fn load() -> Result<Self, BootstrapError> {
        let path = Self::state_dir().join("state.json");
        if !path.exists() {
            return Ok(Self::new());
        }
        let raw = fs::read_to_string(path)?;
        let state: State = serde_json::from_str(&raw)?;
        let mut mgr = Self::new();
        for p in state.playbooks {
            mgr.playbooks.insert(p.id.clone(), p);
        }
        Ok(mgr)
    }
}

#[derive(Serialize, Deserialize)]
struct State {
    playbooks: Vec<Playbook>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_playbook() -> Playbook {
        let mut p = Playbook::new("pb1", "Base Setup", vec!["web1".into()]).unwrap();
        p.add_task(PlaybookTask {
            name: "Install packages".into(),
            module: "package".into(),
            args: BTreeMap::from([("name".into(), "nginx".into())]),
        })
        .unwrap();
        p
    }

    #[test]
    fn test_playbook_creation_aaa() {
        // Arrange / Act
        let p = Playbook::new("p1", "Setup", vec!["h1".into()]).unwrap();
        // Assert
        assert_eq!(p.status, PlaybookStatus::Draft);
        assert!(p.tasks.is_empty());
    }

    #[test]
    fn test_playbook_empty_id_rejected_aaa() {
        // Arrange / Act
        let res = Playbook::new("", "Setup", vec!["h1".into()]);
        // Assert
        assert!(matches!(res, Err(BootstrapError::InvalidPlaybook(_))));
    }

    #[test]
    fn test_playbook_no_hosts_rejected_aaa() {
        // Arrange / Act
        let res = Playbook::new("p1", "Setup", vec![]);
        // Assert
        assert!(matches!(res, Err(BootstrapError::InvalidPlaybook(_))));
    }

    #[test]
    fn test_add_task_marks_ready_aaa() {
        // Arrange
        let mut p = Playbook::new("p1", "Setup", vec!["h1".into()]).unwrap();
        // Act
        p.add_task(PlaybookTask {
            name: "t".into(),
            module: "copy".into(),
            args: BTreeMap::new(),
        })
        .unwrap();
        // Assert
        assert_eq!(p.status, PlaybookStatus::Ready);
        assert!(p.is_ready());
    }

    #[test]
    fn test_task_empty_module_rejected_aaa() {
        // Arrange
        let mut p = Playbook::new("p1", "Setup", vec!["h1".into()]).unwrap();
        // Act
        let res = p.add_task(PlaybookTask {
            name: "t".into(),
            module: "".into(),
            args: BTreeMap::new(),
        });
        // Assert
        assert!(res.is_err());
    }

    #[test]
    fn test_status_transitions_aaa() {
        // Arrange
        let mut p = sample_playbook();
        // Act / Assert
        p.mark_applied();
        assert_eq!(p.status, PlaybookStatus::Applied);
        p.mark_failed();
        assert_eq!(p.status, PlaybookStatus::Failed);
        assert!(!p.is_ready());
    }

    #[test]
    fn test_inventory_add_and_get_aaa() {
        // Arrange
        let mut inv = Inventory::default();
        inv.add_host("web1", HostEntry::new("10.0.0.1", "deploy"))
            .unwrap();
        // Act
        let host = inv.get_host("web1").unwrap();
        // Assert
        assert_eq!(host.ssh_target(), "deploy@10.0.0.1:22");
    }

    #[test]
    fn test_inventory_missing_host_aaa() {
        // Arrange
        let inv = Inventory::default();
        // Act
        let res = inv.get_host("nope");
        // Assert
        assert!(matches!(res, Err(BootstrapError::HostNotFound(_))));
    }

    #[test]
    fn test_inventory_resolve_all_aaa() {
        // Arrange
        let mut inv = Inventory::default();
        inv.add_host("web1", HostEntry::new("10.0.0.1", "u"))
            .unwrap();
        inv.add_host("web2", HostEntry::new("10.0.0.2", "u"))
            .unwrap();
        inv.add_host("db1", HostEntry::new("10.0.0.3", "u"))
            .unwrap();
        // Act
        let all = inv.resolve("all");
        let web = inv.resolve("web");
        // Assert
        assert_eq!(all.len(), 3);
        assert_eq!(web.len(), 2);
    }

    #[test]
    fn test_manager_add_duplicate_rejected_aaa() {
        // Arrange
        let mut mgr = BootstrapManager::new();
        mgr.add_playbook(sample_playbook()).unwrap();
        // Act
        let res = mgr.add_playbook(sample_playbook());
        // Assert
        assert!(res.is_err());
    }

    #[test]
    fn test_manager_get_missing_playbook_aaa() {
        // Arrange
        let mgr = BootstrapManager::new();
        // Act
        let res = mgr.get_playbook("missing");
        // Assert
        assert!(matches!(res, Err(BootstrapError::PlaybookNotFound(_))));
    }

    #[test]
    fn test_validate_unknown_host_fails_aaa() {
        // Arrange
        let mut mgr = BootstrapManager::new();
        mgr.add_playbook(sample_playbook()).unwrap();
        // Act
        let res = mgr.validate("pb1");
        // Assert
        assert!(matches!(res, Err(BootstrapError::HostNotFound(_))));
    }

    #[test]
    fn test_validate_success_aaa() {
        // Arrange
        let mut mgr = BootstrapManager::new();
        mgr.add_playbook(sample_playbook()).unwrap();
        mgr.inventory
            .add_host("web1", HostEntry::new("10.0.0.1", "deploy"))
            .unwrap();
        // Act
        let res = mgr.validate("pb1");
        // Assert
        assert!(res.is_ok());
    }

    #[test]
    fn test_playbook_json_roundtrip_aaa() {
        // Arrange
        let p = sample_playbook();
        // Act
        let json = serde_json::to_string(&p).unwrap();
        let back: Playbook = serde_json::from_str(&json).unwrap();
        // Assert
        assert_eq!(back.id, "pb1");
        assert_eq!(back.tasks.len(), 1);
    }
}
