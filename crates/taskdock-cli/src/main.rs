use chrono::Utc;
use clap::{Parser, Subcommand};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use taskdock_core::config::{db_path, load_app_config, load_local_vars};
use taskdock_core::db::Database;
use taskdock_core::mirror::export_all;
use taskdock_core::models::{
    now_utc_iso, slugify, Cluster, Priority, RunTrigger, TodoItem, TodoStatus,
};
use taskdock_core::runner::run_zero_llm_job;
use taskdock_core::sync::git_sync::GitSyncProvider;
use taskdock_core::sync::SyncProvider;
use uuid::Uuid;

#[derive(Parser)]
#[command(name = "taskdock-cli", about = "Safe CLI for AI agents and scripts to interact with TaskDock")]
struct Cli {
    /// Override SQLite database path
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    /// Override Private Hub directory
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    /// Output compact JSON for scripting
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List open todos (or all with --all)
    List {
        #[arg(long)]
        cluster: Option<String>,
        #[arg(long)]
        all: bool,
    },
    /// Add a new todo item safely via SQLite WAL
    Add {
        title: String,
        #[arg(long, default_value = "default")]
        cluster: String,
        #[arg(long, default_value = "normal")]
        priority: String,
        #[arg(long)]
        due: Option<String>,
        #[arg(long, default_value = "")]
        notes: String,
    },
    /// Mark a todo done by id or unique title prefix
    Done {
        id_or_title: String,
    },
    /// List clusters
    Clusters,
    /// List recurring jobs
    Jobs,
    /// Trigger a Zero-LLM script job manually
    Run {
        job_id_or_slug: String,
    },
    /// Export mirror files and run fail-closed Git sync
    Sync,
}

fn resolve_paths(cli: &Cli) -> (PathBuf, Option<PathBuf>, String, String) {
    let cfg = load_app_config();
    let db = cli.db.clone().unwrap_or_else(db_path);
    // Avoid accidentally exporting to the configured Private Hub when testing against an override --db.
    let data = if let Some(explicit) = cli.data_dir.clone() {
        Some(explicit)
    } else if cli.db.is_some() {
        None
    } else {
        cfg.data_dir.as_deref().map(PathBuf::from)
    };
    (db, data, cfg.machine_role, cfg.machine_name)
}

fn maybe_export(db: &Database, data_dir: Option<&PathBuf>) {
    if let Some(dir) = data_dir {
        if dir.is_dir() {
            let _ = export_all(db, dir);
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let (db_file, data_dir, role, host) = resolve_paths(&cli);
    let db = match Database::open(&db_file) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(1);
        }
    };

    match &cli.command {
        Commands::List { cluster, all } => {
            let clusters = db.list_clusters(false).unwrap_or_default();
            let mut todos = db.list_todos(false).unwrap_or_default();
            if !all {
                todos.retain(|t| t.status == TodoStatus::Open);
            }
            if let Some(cf) = cluster {
                let cf_l = cf.to_ascii_lowercase();
                let match_ids: Vec<String> = clusters
                    .iter()
                    .filter(|c| c.id.to_ascii_lowercase() == cf_l || c.slug.to_ascii_lowercase() == cf_l || c.name.to_ascii_lowercase().contains(&cf_l))
                    .map(|c| c.id.clone())
                    .collect();
                todos.retain(|t| match_ids.contains(&t.cluster_id));
            }
            if cli.json {
                let counts = db.compute_counts(Utc::now()).unwrap();
                println!("{}", serde_json::to_string_pretty(&json!({ "counts": counts, "todos": todos })).unwrap());
            } else {
                for t in todos {
                    let cname = clusters.iter().find(|c| c.id == t.cluster_id).map(|c| c.name.as_str()).unwrap_or(&t.cluster_id);
                    let mark = if t.status == TodoStatus::Done { "x" } else { " " };
                    let due = t.due_date.as_deref().unwrap_or("-");
                    println!("[{mark}] ({cname}) {} | due={due} | id={}", t.title, t.id);
                }
            }
        }
        Commands::Add {
            title,
            cluster,
            priority,
            due,
            notes,
        } => {
            let clusters = db.list_clusters(false).unwrap_or_default();
            let cl_l = cluster.to_ascii_lowercase();
            let cluster_id = if let Some(c) = clusters.iter().find(|c| c.id.to_ascii_lowercase() == cl_l || c.slug.to_ascii_lowercase() == cl_l || c.name.to_ascii_lowercase() == cl_l) {
                c.id.clone()
            } else if let Some(first) = clusters.first().filter(|_| cluster == "default") {
                first.id.clone()
            } else {
                let slug = slugify(cluster);
                let new_c = Cluster {
                    id: slug.clone(),
                    slug,
                    name: cluster.clone(),
                    description: String::new(),
                    color: "#0ea5e9".to_string(),
                    sort_order: clusters.len() as i32,
                    updated_at_utc: now_utc_iso(),
                    updated_by_host: host.clone(),
                    deleted_at_utc: None,
                };
                if let Err(e) = db.upsert_cluster(&new_c) {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
                new_c.id
            };

            let now = now_utc_iso();
            let todo = TodoItem {
                id: Uuid::new_v4().to_string(),
                cluster_id,
                title: title.trim().to_string(),
                notes: notes.clone(),
                priority: Priority::from_str_lossy(priority),
                status: TodoStatus::Open,
                due_date: due.clone(),
                due_time_vn: None,
                focus_date: None,
                source_job_id: None,
                sort_order: 0,
                created_at_utc: now.clone(),
                completed_at_utc: None,
                updated_at_utc: now,
                updated_by_host: host.clone(),
                deleted_at_utc: None,
            };
            if let Err(e) = db.upsert_todo(&todo) {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
            maybe_export(&db, data_dir.as_ref());
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&todo).unwrap());
            } else {
                println!("Added: {} (id={})", todo.title, todo.id);
            }
        }
        Commands::Done { id_or_title } => {
            let needle = id_or_title.to_ascii_lowercase();
            let todos = db.list_todos(false).unwrap_or_default();
            let target = todos
                .iter()
                .find(|t| t.id == *id_or_title)
                .or_else(|| todos.iter().find(|t| t.status == TodoStatus::Open && t.title.to_ascii_lowercase().starts_with(&needle)));
            let Some(item) = target else {
                eprintln!("ERROR: Todo not found: {id_or_title}");
                std::process::exit(1);
            };
            match db.set_todo_status_with_undo(&item.id, TodoStatus::Done, &host) {
                Ok((updated, _)) => {
                    maybe_export(&db, data_dir.as_ref());
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                    } else {
                        println!("Done: {}", updated.title);
                    }
                }
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Clusters => {
            let clusters = db.list_clusters(false).unwrap_or_default();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&clusters).unwrap());
            } else {
                for c in clusters {
                    println!("{} ({}) — {}", c.name, c.slug, c.description);
                }
            }
        }
        Commands::Jobs => {
            let jobs = db.list_jobs(false).unwrap_or_default();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&jobs).unwrap());
            } else {
                for j in jobs {
                    println!("{} | slug={} | enabled={} | hosts={}", j.name, j.slug, j.enabled, j.allowed_hosts.join(","));
                }
            }
        }
        Commands::Run { job_id_or_slug } => {
            let jobs = db.list_jobs(false).unwrap_or_default();
            let Some(job) = jobs.iter().find(|j| j.id == *job_id_or_slug || j.slug == *job_id_or_slug) else {
                eprintln!("ERROR: Job not found: {job_id_or_slug}");
                std::process::exit(1);
            };
            let local_vars = load_local_vars(data_dir.as_deref(), &role, &host);
            let cancel = Arc::new(AtomicBool::new(false));
            let is_json = cli.json;
            let record = run_zero_llm_job(
                job,
                &local_vars,
                RunTrigger::Cli,
                None,
                &host,
                cancel,
                move |stream, line| {
                    if !is_json {
                        eprintln!("[{stream}] {line}");
                    }
                },
            );
            let _ = db.insert_run(&record);
            maybe_export(&db, data_dir.as_ref());
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&record).unwrap());
            } else {
                println!("{} — {}", record.status.as_str(), record.summary_en);
            }
        }
        Commands::Sync => {
            let Some(dir) = data_dir.as_ref() else {
                eprintln!("ERROR: No Private Hub data_dir configured.");
                std::process::exit(1);
            };
            let report = GitSyncProvider.sync_now(&db, dir, &host);
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!("{:?}: {}", report.status, report.message_en);
            }
        }
    }
}

