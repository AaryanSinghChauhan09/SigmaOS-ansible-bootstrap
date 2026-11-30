#![forbid(unsafe_code)]
//! sigmaos-ansible-bootstrap — declarative host configuration for SigmaOS.
use sigmaos_ansible_bootstrap::*;
use std::collections::BTreeMap;
use std::process::exit;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mgr = BootstrapManager::load().unwrap_or_else(|_| BootstrapManager::new());

    match args.first().map(String::as_str) {
        Some("add-host") => {
            let name = args.get(1).cloned().unwrap_or_default();
            let addr = args.get(2).cloned().unwrap_or_default();
            let user = args.get(3).cloned().unwrap_or_else(|| "root".into());
            if let Err(e) = mgr.inventory.add_host(&name, HostEntry::new(&addr, &user)) {
                eprintln!("error: {e}");
                exit(1);
            }
            let _ = mgr.save();
            println!("host {name} added");
        }
        Some("add-playbook") => {
            let id = args.get(1).cloned().unwrap_or_default();
            let name = args.get(2).cloned().unwrap_or_default();
            let hosts: Vec<String> = args.iter().skip(3).cloned().collect();
            match Playbook::new(&id, &name, hosts).and_then(|p| mgr.add_playbook(p)) {
                Ok(_) => {
                    let _ = mgr.save();
                    println!("playbook {id} added");
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    exit(1);
                }
            }
        }
        Some("add-task") => {
            let id = args.get(1).cloned().unwrap_or_default();
            let task_name = args.get(2).cloned().unwrap_or_default();
            let module = args.get(3).cloned().unwrap_or_default();
            let mut kv = BTreeMap::new();
            for a in args.iter().skip(4) {
                if let Some((k, v)) = a.split_once('=') {
                    kv.insert(k.to_string(), v.to_string());
                }
            }
            match mgr.get_playbook_mut(&id).and_then(|p| {
                p.add_task(PlaybookTask {
                    name: task_name,
                    module,
                    args: kv,
                })
            }) {
                Ok(_) => {
                    let _ = mgr.save();
                    println!("task added to {id}");
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    exit(1);
                }
            }
        }
        Some("validate") => {
            let id = args.get(1).cloned().unwrap_or_default();
            match mgr.validate(&id) {
                Ok(_) => println!("playbook {id} valid"),
                Err(e) => {
                    eprintln!("error: {e}");
                    exit(1);
                }
            }
        }
        Some("list") => {
            for p in mgr.playbooks.values() {
                println!(
                    "{} [{}] {} task(s)",
                    p.id,
                    format!("{:?}", p.status),
                    p.tasks.len()
                );
            }
        }
        Some("hosts") => {
            for (name, h) in &mgr.inventory.hosts {
                println!("{name} -> {}", h.ssh_target());
            }
        }
        _ => {
            println!("Usage: sigmaos-ansible-bootstrap <command>");
            println!("  add-host <name> <addr> [user]");
            println!("  add-playbook <id> <name> <host...>");
            println!("  add-task <playbook-id> <task-name> <module> [k=v...]");
            println!("  validate <playbook-id>");
            println!("  list | hosts");
        }
    }
}
