use std::fmt;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process;

use chrono::{Datelike, Local, NaiveDate, Weekday};
use clap::{Parser, Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};

// ── Data types ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
enum Status {
    Inbox,
    Next,
    Active,
    Waiting,
    Someday,
    Done,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Status::Inbox => write!(f, "inbox"),
            Status::Next => write!(f, "next"),
            Status::Active => write!(f, "active"),
            Status::Waiting => write!(f, "waiting"),
            Status::Someday => write!(f, "someday"),
            Status::Done => write!(f, "done"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ViewMode {
    Heartbeat,
    Session,
    Full,
}

#[derive(Debug, Serialize, Deserialize)]
struct NextId {
    task: u32,
    date: u32,
}

#[derive(Debug, Serialize, Deserialize)]
struct Task {
    id: String,
    title: String,
    status: Status,
    project: Option<String>,
    due: Option<String>,
    created: String,
    completed: Option<String>,
    notes: Option<String>,
    waiting_on: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct KeyDate {
    id: String,
    title: String,
    next_occurrence: String,
    recurrence: Option<String>,
    notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct GtdData {
    version: u32,
    next_id: NextId,
    tasks: Vec<Task>,
    dates: Vec<KeyDate>,
}

impl GtdData {
    fn empty() -> Self {
        GtdData {
            version: 1,
            next_id: NextId { task: 1, date: 1 },
            tasks: Vec::new(),
            dates: Vec::new(),
        }
    }

    fn next_task_id(&mut self) -> String {
        let n = self.next_id.task;
        self.next_id.task = n + 1;
        format!("t{n:03}")
    }

    fn next_date_id(&mut self) -> String {
        let n = self.next_id.date;
        self.next_id.date = n + 1;
        format!("d{n:03}")
    }

    fn find_task_mut(&mut self, id: &str) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    fn find_date_mut(&mut self, id: &str) -> Option<&mut KeyDate> {
        self.dates.iter_mut().find(|d| d.id == id)
    }

    fn auto_advance_dates(&mut self) -> bool {
        let today = today_str();
        let mut changed = false;
        for d in &mut self.dates {
            if let Some(ref rec) = d.recurrence {
                while d.next_occurrence < today {
                    let prev = d.next_occurrence.clone();
                    d.next_occurrence = advance_recurrence(rec, &d.next_occurrence);
                    if d.next_occurrence == prev {
                        break; // unrecognized pattern — don't spin forever
                    }
                    changed = true;
                }
            }
        }
        changed
    }
}

// ── Data I/O ─────────────────────────────────────────────────────────────────

fn data_path() -> PathBuf {
    match std::env::var("GTD_DATA") {
        Ok(p) => PathBuf::from(p),
        Err(_) => {
            let home = std::env::var("HOME").expect("HOME not set");
            PathBuf::from(home).join(".gtd/tasks.json")
        }
    }
}

fn load_data(path: &PathBuf) -> GtdData {
    if !path.exists() {
        return GtdData::empty();
    }
    let content = fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("Failed to read {}: {e}", path.display());
        process::exit(1);
    });
    serde_json::from_str(&content).unwrap_or_else(|e| {
        eprintln!("Failed to parse {}: {e}", path.display());
        process::exit(1);
    })
}

fn save_data(path: &PathBuf, data: &GtdData) {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).ok();
    }
    let dir = path.parent().unwrap_or(std::path::Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(dir).unwrap_or_else(|e| {
        eprintln!("Failed to create temp file: {e}");
        process::exit(1);
    });
    let json = serde_json::to_string_pretty(data).unwrap();
    writeln!(tmp, "{json}").unwrap_or_else(|e| {
        eprintln!("Failed to write temp file: {e}");
        process::exit(1);
    });
    tmp.persist(path).unwrap_or_else(|e| {
        eprintln!("Failed to persist data file: {e}");
        process::exit(1);
    });
}

// ── Date helpers ─────────────────────────────────────────────────────────────

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn today_str() -> String {
    today().format("%Y-%m-%d").to_string()
}

fn parse_weekday(name: &str) -> Weekday {
    match name.to_lowercase().as_str() {
        "monday" => Weekday::Mon,
        "tuesday" => Weekday::Tue,
        "wednesday" => Weekday::Wed,
        "thursday" => Weekday::Thu,
        "friday" => Weekday::Fri,
        "saturday" => Weekday::Sat,
        "sunday" => Weekday::Sun,
        _ => Weekday::Mon,
    }
}

fn advance_recurrence(pattern: &str, from_date: &str) -> String {
    let d = NaiveDate::parse_from_str(from_date, "%Y-%m-%d").unwrap_or(today());

    if let Some(day_name) = pattern.strip_prefix("weekly:") {
        let target = parse_weekday(day_name);
        let current = d.weekday();
        let mut days_ahead = (target.num_days_from_monday() as i64)
            - (current.num_days_from_monday() as i64);
        if days_ahead <= 0 {
            days_ahead += 7;
        }
        return (d + chrono::Duration::days(days_ahead))
            .format("%Y-%m-%d")
            .to_string();
    }

    if pattern == "biweekly" {
        return (d + chrono::Duration::weeks(2))
            .format("%Y-%m-%d")
            .to_string();
    }

    if pattern == "monthly" {
        let mut month = d.month() + 1;
        let mut year = d.year();
        if month > 12 {
            month = 1;
            year += 1;
        }
        let day = d.day().min(28);
        return NaiveDate::from_ymd_opt(year, month, day)
            .unwrap_or(d)
            .format("%Y-%m-%d")
            .to_string();
    }

    if let Some(weeks_str) = pattern.strip_suffix('w') {
        if let Ok(weeks) = weeks_str.parse::<i64>() {
            return (d + chrono::Duration::weeks(weeks))
                .format("%Y-%m-%d")
                .to_string();
        }
    }

    if let Some(day_str) = pattern.strip_prefix("monthly:") {
        if let Ok(day_of_month) = day_str.parse::<u32>() {
            let mut month = d.month() + 1;
            let mut year = d.year();
            if month > 12 {
                month = 1;
                year += 1;
            }
            let day = day_of_month.min(28);
            return NaiveDate::from_ymd_opt(year, month, day)
                .unwrap_or(d)
                .format("%Y-%m-%d")
                .to_string();
        }
    }

    from_date.to_string()
}

// ── CLI ──────────────────────────────────────────────────────────────────────

#[derive(Parser)]
#[command(name = "gtd", about = "GTD task and date manager")]
struct Cli {
    /// Run self-tests
    #[arg(long)]
    self_test: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Add a task
    Add {
        title: String,
        #[arg(long, default_value = "inbox")]
        status: Status,
        #[arg(short, long)]
        project: Option<String>,
        #[arg(short, long)]
        due: Option<String>,
        #[arg(short, long)]
        notes: Option<String>,
        #[arg(short, long)]
        waiting_on: Option<String>,
    },
    /// Mark a task done
    Done { id: String },
    /// Drop a task
    Drop { id: String },
    /// Edit a task or date
    Edit {
        id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        status: Option<Status>,
        #[arg(short, long)]
        project: Option<String>,
        #[arg(short, long)]
        due: Option<String>,
        #[arg(short, long)]
        notes: Option<String>,
        #[arg(short, long)]
        waiting_on: Option<String>,
    },
    /// Show item detail
    Show { id: String },
    /// List tasks
    List {
        #[arg(short, long)]
        status: Option<Status>,
        #[arg(short, long)]
        project: Option<String>,
        #[arg(long)]
        due_before: Option<String>,
        #[arg(long)]
        include_done: bool,
    },
    /// List inbox items
    Inbox,
    /// Triage an inbox item
    Triage {
        id: String,
        #[arg(short, long)]
        status: Status,
    },
    /// Add a key date
    AddDate {
        title: String,
        #[arg(long)]
        next: String,
        #[arg(short, long)]
        recurrence: Option<String>,
        #[arg(short, long)]
        notes: Option<String>,
    },
    /// Advance a recurring date
    AdvanceDate { id: String },
    /// List upcoming dates
    ListDates {
        #[arg(long, default_value = "14")]
        within: u32,
    },
    /// Generate context view
    View {
        #[arg(short, long, default_value = "session")]
        mode: ViewMode,
    },
}

// ── Command handlers ─────────────────────────────────────────────────────────

fn cmd_add(
    path: &PathBuf,
    title: String,
    status: Status,
    project: Option<String>,
    due: Option<String>,
    notes: Option<String>,
    waiting_on: Option<String>,
) {
    let mut data = load_data(path);
    let id = data.next_task_id();
    let task = Task {
        id: id.clone(),
        title: title.clone(),
        status,
        project,
        due,
        created: today_str(),
        completed: None,
        notes,
        waiting_on,
    };
    data.tasks.push(task);
    save_data(path, &data);
    println!("Added {id}: {title} [{status}]");
}

fn cmd_done(path: &PathBuf, id: &str) {
    let mut data = load_data(path);
    let task = match data.find_task_mut(id) {
        Some(t) => t,
        None => {
            eprintln!("Task {id} not found");
            process::exit(1);
        }
    };
    task.status = Status::Done;
    task.completed = Some(today_str());
    let title = task.title.clone();
    save_data(path, &data);
    println!("Done {id}: {title}");
}

fn cmd_drop(path: &PathBuf, id: &str) {
    let mut data = load_data(path);
    let task = match data.find_task_mut(id) {
        Some(t) => t,
        None => {
            eprintln!("Task {id} not found");
            process::exit(1);
        }
    };
    task.status = Status::Done;
    task.completed = Some(today_str());
    task.notes = Some(match &task.notes {
        Some(n) => format!("{n} [dropped]"),
        None => "[dropped]".to_string(),
    });
    let title = task.title.clone();
    save_data(path, &data);
    println!("Dropped {id}: {title}");
}

fn cmd_edit(
    path: &PathBuf,
    id: &str,
    title: Option<String>,
    status: Option<Status>,
    project: Option<String>,
    due: Option<String>,
    notes: Option<String>,
    waiting_on: Option<String>,
) {
    let mut data = load_data(path);

    if id.starts_with('t') {
        let task = match data.find_task_mut(id) {
            Some(t) => t,
            None => {
                eprintln!("Item {id} not found");
                process::exit(1);
            }
        };
        if let Some(t) = title {
            task.title = t;
        }
        if let Some(s) = status {
            task.status = s;
            if s == Status::Done && task.completed.is_none() {
                task.completed = Some(today_str());
            }
        }
        if let Some(p) = project {
            task.project = Some(p);
        }
        if let Some(d) = due {
            task.due = if d == "none" { None } else { Some(d) };
        }
        if let Some(n) = notes {
            task.notes = if n == "none" { None } else { Some(n) };
        }
        if let Some(w) = waiting_on {
            task.waiting_on = if w == "none" { None } else { Some(w) };
        }
        let out_title = task.title.clone();
        save_data(path, &data);
        println!("Updated {id}: {out_title}");
    } else if id.starts_with('d') {
        if status.is_some() {
            eprintln!("Cannot set status on a date");
            process::exit(1);
        }
        let date = match data.find_date_mut(id) {
            Some(d) => d,
            None => {
                eprintln!("Item {id} not found");
                process::exit(1);
            }
        };
        if let Some(t) = title {
            date.title = t;
        }
        if let Some(n) = notes {
            date.notes = if n == "none" { None } else { Some(n) };
        }
        let out_title = date.title.clone();
        save_data(path, &data);
        println!("Updated {id}: {out_title}");
    } else {
        eprintln!("Item {id} not found");
        process::exit(1);
    }
}

fn cmd_show(path: &PathBuf, id: &str) {
    let data = load_data(path);

    if id.starts_with('t') {
        let task = match data.tasks.iter().find(|t| t.id == id) {
            Some(t) => t,
            None => {
                eprintln!("Item {id} not found");
                process::exit(1);
            }
        };
        println!("  id: {}", task.id);
        println!("  title: {}", task.title);
        println!("  status: {}", task.status);
        if let Some(ref p) = task.project {
            println!("  project: {p}");
        }
        if let Some(ref d) = task.due {
            println!("  due: {d}");
        }
        println!("  created: {}", task.created);
        if let Some(ref c) = task.completed {
            println!("  completed: {c}");
        }
        if let Some(ref n) = task.notes {
            println!("  notes: {n}");
        }
        if let Some(ref w) = task.waiting_on {
            println!("  waiting_on: {w}");
        }
    } else if id.starts_with('d') {
        let date = match data.dates.iter().find(|d| d.id == id) {
            Some(d) => d,
            None => {
                eprintln!("Item {id} not found");
                process::exit(1);
            }
        };
        println!("  id: {}", date.id);
        println!("  title: {}", date.title);
        println!("  next_occurrence: {}", date.next_occurrence);
        if let Some(ref r) = date.recurrence {
            println!("  recurrence: {r}");
        }
        if let Some(ref n) = date.notes {
            println!("  notes: {n}");
        }
    } else {
        eprintln!("Item {id} not found");
        process::exit(1);
    }
}

fn cmd_list(
    path: &PathBuf,
    status: Option<Status>,
    project: Option<String>,
    due_before: Option<String>,
    include_done: bool,
) {
    let data = load_data(path);
    let tasks: Vec<&Task> = data
        .tasks
        .iter()
        .filter(|t| {
            if let Some(s) = status {
                return t.status == s;
            }
            if !include_done && t.status == Status::Done {
                return false;
            }
            true
        })
        .filter(|t| {
            if let Some(ref p) = project {
                return t.project.as_deref() == Some(p.as_str());
            }
            true
        })
        .filter(|t| {
            if let Some(ref db) = due_before {
                return t.due.as_ref().is_some_and(|d| d.as_str() <= db.as_str());
            }
            true
        })
        .collect();

    if tasks.is_empty() {
        println!("No tasks found.");
        return;
    }

    for t in tasks {
        let mut parts = vec![t.id.clone(), t.title.clone()];
        if let Some(ref p) = t.project {
            parts.push(format!("[{p}]"));
        }
        if let Some(ref d) = t.due {
            parts.push(format!("(due {d})"));
        }
        if t.status == Status::Waiting {
            if let Some(ref w) = t.waiting_on {
                parts.push(format!("— waiting on: {w}"));
            }
        }
        println!("  {} ({})", parts.join(" "), t.status);
    }
}

fn cmd_add_date(
    path: &PathBuf,
    title: String,
    next: String,
    recurrence: Option<String>,
    notes: Option<String>,
) {
    let mut data = load_data(path);
    let id = data.next_date_id();
    let date = KeyDate {
        id: id.clone(),
        title: title.clone(),
        next_occurrence: next.clone(),
        recurrence,
        notes,
    };
    data.dates.push(date);
    save_data(path, &data);
    println!("Added {id}: {title} (next: {next})");
}

fn cmd_advance_date(path: &PathBuf, id: &str) {
    let mut data = load_data(path);
    let date = match data.find_date_mut(id) {
        Some(d) => d,
        None => {
            eprintln!("Date {id} not found");
            process::exit(1);
        }
    };
    let rec = match &date.recurrence {
        Some(r) => r.clone(),
        None => {
            eprintln!("Date {id} has no recurrence pattern");
            process::exit(1);
        }
    };
    let old = date.next_occurrence.clone();
    date.next_occurrence = advance_recurrence(&rec, &date.next_occurrence);
    let new = date.next_occurrence.clone();
    save_data(path, &data);
    println!("Advanced {id}: {old} \u{2192} {new}");
}

fn cmd_list_dates(path: &PathBuf, within: u32) {
    let mut data = load_data(path);
    data.auto_advance_dates();
    save_data(path, &data);

    let cutoff = (today() + chrono::Duration::days(within as i64))
        .format("%Y-%m-%d")
        .to_string();

    let mut dates: Vec<&KeyDate> = data
        .dates
        .iter()
        .filter(|d| d.next_occurrence.as_str() <= cutoff.as_str())
        .collect();
    dates.sort_by(|a, b| a.next_occurrence.cmp(&b.next_occurrence));

    if dates.is_empty() {
        println!("No dates within {within} days.");
        return;
    }

    for d in dates {
        let rec = d.recurrence.as_deref().unwrap_or("one-time");
        print!("  {} {} ({}) {rec}", d.id, d.title, d.next_occurrence);
        if let Some(ref n) = d.notes {
            print!("\n       {n}");
        }
        println!();
    }
}

// ── Views ────────────────────────────────────────────────────────────────────

fn view_heartbeat(data: &GtdData) {
    let today_s = today_str();
    let tomorrow = (today() + chrono::Duration::days(2))
        .format("%Y-%m-%d")
        .to_string();
    let mut lines: Vec<String> = Vec::new();

    // Overdue tasks
    for t in &data.tasks {
        if t.status != Status::Done
            && t.status != Status::Someday
            && t.due.as_ref().is_some_and(|d| d.as_str() < today_s.as_str())
        {
            lines.push(format!(
                "OVERDUE: {} {} (due {})",
                t.id,
                t.title,
                t.due.as_ref().unwrap()
            ));
        }
    }

    // Due soon (within 2 days)
    for t in &data.tasks {
        if t.status != Status::Done
            && t.status != Status::Someday
            && t.due
                .as_ref()
                .is_some_and(|d| d.as_str() >= today_s.as_str() && d.as_str() <= tomorrow.as_str())
        {
            lines.push(format!(
                "DUE: {} {} (due {})",
                t.id,
                t.title,
                t.due.as_ref().unwrap()
            ));
        }
    }

    // Upcoming dates (within 2 days)
    let mut upcoming: Vec<&KeyDate> = data
        .dates
        .iter()
        .filter(|d| d.next_occurrence.as_str() <= tomorrow.as_str())
        .collect();
    upcoming.sort_by(|a, b| a.next_occurrence.cmp(&b.next_occurrence));
    for d in upcoming {
        lines.push(format!(
            "UPCOMING: {} {} ({})",
            d.id, d.title, d.next_occurrence
        ));
    }

    // Inbox count
    let inbox_count = data.tasks.iter().filter(|t| t.status == Status::Inbox).count();
    if inbox_count > 0 {
        let s = if inbox_count != 1 { "s" } else { "" };
        lines.push(format!(
            "INBOX({inbox_count}): {inbox_count} item{s} need triage"
        ));
    }

    if lines.is_empty() {
        println!("GTD_OK");
    } else {
        println!("## GTD Pulse");
        for line in &lines {
            println!("{line}");
        }
    }
}

fn view_session(data: &GtdData) {
    println!("## GTD Status");

    for status in [Status::Active, Status::Next, Status::Waiting] {
        let tasks: Vec<&Task> = data.tasks.iter().filter(|t| t.status == status).collect();
        if tasks.is_empty() {
            continue;
        }
        let label = format!("{status}").to_uppercase();
        println!("{label}:");
        for t in &tasks {
            let mut parts = vec![format!("  {} {}", t.id, t.title)];
            if let Some(ref p) = t.project {
                parts.push(format!("[{p}]"));
            }
            if let Some(ref d) = t.due {
                parts.push(format!("(due {d})"));
            }
            if status == Status::Waiting {
                if let Some(ref w) = t.waiting_on {
                    parts.push(format!("\u{2014} waiting on: {w}"));
                }
            }
            println!("{}", parts.join(" "));
        }
    }

    // Inbox count
    let inbox: Vec<&Task> = data
        .tasks
        .iter()
        .filter(|t| t.status == Status::Inbox)
        .collect();
    if !inbox.is_empty() {
        let ids: Vec<&str> = inbox.iter().map(|t| t.id.as_str()).collect();
        println!("INBOX({}): {}", inbox.len(), ids.join(", "));
    }

    // Someday count
    let someday_count = data
        .tasks
        .iter()
        .filter(|t| t.status == Status::Someday)
        .count();
    if someday_count > 0 {
        println!("SOMEDAY({someday_count} hidden \u{2014} use `gtd list --status someday`)");
    }

    // Dates within 14 days
    let cutoff = (today() + chrono::Duration::days(14))
        .format("%Y-%m-%d")
        .to_string();
    let mut dates: Vec<&KeyDate> = data
        .dates
        .iter()
        .filter(|d| d.next_occurrence.as_str() <= cutoff.as_str())
        .collect();
    dates.sort_by(|a, b| a.next_occurrence.cmp(&b.next_occurrence));
    if !dates.is_empty() {
        println!("\nUPCOMING DATES (14d):");
        for d in dates {
            let rec = d.recurrence.as_deref().unwrap_or("one-time");
            println!("  {} {} ({}) {rec}", d.id, d.title, d.next_occurrence);
        }
    }
}

fn view_full(data: &GtdData) {
    println!("## GTD Full Review");

    for status in [
        Status::Inbox,
        Status::Active,
        Status::Next,
        Status::Waiting,
        Status::Someday,
    ] {
        let tasks: Vec<&Task> = data.tasks.iter().filter(|t| t.status == status).collect();
        if tasks.is_empty() {
            continue;
        }
        let label = format!("{status}");
        let label_title = {
            let mut c = label.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().to_string() + c.as_str(),
            }
        };
        println!("\n### {label_title}");
        for t in &tasks {
            let mut parts = vec![format!("- {} {}", t.id, t.title)];
            if let Some(ref p) = t.project {
                parts.push(format!("[{p}]"));
            }
            if let Some(ref d) = t.due {
                parts.push(format!("(due {d})"));
            }
            if status == Status::Waiting {
                if let Some(ref w) = t.waiting_on {
                    parts.push(format!("\u{2014} waiting on: {w}"));
                }
            }
            println!("{}", parts.join(" "));
            if let Some(ref n) = t.notes {
                println!("  Notes: {n}");
            }
        }
    }

    // Recently done (last 7 days)
    let week_ago = (today() - chrono::Duration::days(7))
        .format("%Y-%m-%d")
        .to_string();
    let done: Vec<&Task> = data
        .tasks
        .iter()
        .filter(|t| {
            t.status == Status::Done
                && t.completed
                    .as_ref()
                    .is_some_and(|c| c.as_str() >= week_ago.as_str())
        })
        .collect();
    if !done.is_empty() {
        println!("\n### Recently Done (7d)");
        for t in &done {
            let mut parts = vec![format!("- {} {}", t.id, t.title)];
            if let Some(ref p) = t.project {
                parts.push(format!("[{p}]"));
            }
            parts.push(format!("(done {})", t.completed.as_ref().unwrap()));
            println!("{}", parts.join(" "));
        }
    }

    // All dates
    let mut dates: Vec<&KeyDate> = data.dates.iter().collect();
    dates.sort_by(|a, b| a.next_occurrence.cmp(&b.next_occurrence));
    if !dates.is_empty() {
        println!("\n### All Dates");
        for d in dates {
            let rec = d.recurrence.as_deref().unwrap_or("one-time");
            println!(
                "- {} {} \u{2014} {rec} \u{2014} next: {}",
                d.id, d.title, d.next_occurrence
            );
            if let Some(ref n) = d.notes {
                println!("  Notes: {n}");
            }
        }
    }
}

fn cmd_view(path: &PathBuf, mode: ViewMode) {
    let mut data = load_data(path);
    let changed = data.auto_advance_dates();
    if changed {
        save_data(path, &data);
    }
    match mode {
        ViewMode::Heartbeat => view_heartbeat(&data),
        ViewMode::Session => view_session(&data),
        ViewMode::Full => view_full(&data),
    }
}

// ── Self-test ────────────────────────────────────────────────────────────────

fn self_test() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test_tasks.json");

    // Test empty load
    let data = load_data(&path);
    assert_eq!(data.next_id.task, 1);
    assert_eq!(data.next_id.date, 1);

    // Test add + save
    let mut data = load_data(&path);
    let tid = data.next_task_id();
    assert_eq!(tid, "t001");
    data.tasks.push(Task {
        id: tid,
        title: "Test task".into(),
        status: Status::Inbox,
        project: Some("test".into()),
        due: Some("2026-03-25".into()),
        created: today_str(),
        completed: None,
        notes: None,
        waiting_on: None,
    });
    save_data(&path, &data);

    // Test persistence
    let data = load_data(&path);
    assert_eq!(data.tasks.len(), 1);
    assert_eq!(data.tasks[0].id, "t001");

    // Test done
    let mut data = load_data(&path);
    data.tasks[0].status = Status::Done;
    data.tasks[0].completed = Some(today_str());
    save_data(&path, &data);
    let data = load_data(&path);
    assert!(matches!(data.tasks[0].status, Status::Done));

    // Test date add
    let mut data = load_data(&path);
    let did = data.next_date_id();
    assert_eq!(did, "d001");
    data.dates.push(KeyDate {
        id: did,
        title: "Test date".into(),
        next_occurrence: "2026-01-01".into(),
        recurrence: Some("biweekly".into()),
        notes: None,
    });
    save_data(&path, &data);

    // Test auto-advance
    let mut data = load_data(&path);
    let changed = data.auto_advance_dates();
    assert!(changed);
    assert!(data.dates[0].next_occurrence.as_str() > "2026-01-01");

    // Test recurrence patterns
    assert_eq!(advance_recurrence("biweekly", "2026-03-23"), "2026-04-06");
    assert_eq!(advance_recurrence("6w", "2026-03-10"), "2026-04-21");
    assert_eq!(
        advance_recurrence("weekly:monday", "2026-03-23"),
        "2026-03-30"
    );
    assert_eq!(advance_recurrence("monthly:1", "2026-03-15"), "2026-04-01");

    println!("All tests passed.");
}

// ── Unit tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    // ── Recurrence ───────────────────────────────────────────────────────

    #[test]
    fn recurrence_biweekly() {
        assert_eq!(advance_recurrence("biweekly", "2026-03-23"), "2026-04-06");
        assert_eq!(advance_recurrence("biweekly", "2026-12-25"), "2027-01-08");
    }

    #[test]
    fn recurrence_nw() {
        assert_eq!(advance_recurrence("6w", "2026-03-10"), "2026-04-21");
        assert_eq!(advance_recurrence("1w", "2026-03-23"), "2026-03-30");
        assert_eq!(advance_recurrence("4w", "2026-12-15"), "2027-01-12");
    }

    #[test]
    fn recurrence_weekly_same_day_advances_by_7() {
        // March 23, 2026 is a Monday
        assert_eq!(
            advance_recurrence("weekly:monday", "2026-03-23"),
            "2026-03-30"
        );
    }

    #[test]
    fn recurrence_weekly_different_day() {
        // March 23, 2026 is a Monday, next Friday is March 27
        assert_eq!(
            advance_recurrence("weekly:friday", "2026-03-23"),
            "2026-03-27"
        );
    }

    #[test]
    fn recurrence_weekly_next_day() {
        // March 23, 2026 is a Monday, next Tuesday is March 24
        assert_eq!(
            advance_recurrence("weekly:tuesday", "2026-03-23"),
            "2026-03-24"
        );
    }

    #[test]
    fn recurrence_weekly_previous_day_wraps() {
        // March 23, 2026 is a Monday, next Sunday is March 29
        assert_eq!(
            advance_recurrence("weekly:sunday", "2026-03-23"),
            "2026-03-29"
        );
    }

    #[test]
    fn recurrence_monthly() {
        assert_eq!(advance_recurrence("monthly:1", "2026-03-15"), "2026-04-01");
        assert_eq!(advance_recurrence("monthly:15", "2026-03-15"), "2026-04-15");
    }

    #[test]
    fn recurrence_monthly_year_rollover() {
        assert_eq!(
            advance_recurrence("monthly:1", "2026-12-15"),
            "2027-01-01"
        );
    }

    #[test]
    fn recurrence_monthly_day_clamped_to_28() {
        // Day 31 gets clamped to 28 (safe for all months)
        assert_eq!(
            advance_recurrence("monthly:31", "2026-01-31"),
            "2026-02-28"
        );
    }

    #[test]
    fn recurrence_bare_monthly() {
        assert_eq!(advance_recurrence("monthly", "2026-03-25"), "2026-04-25");
        assert_eq!(advance_recurrence("monthly", "2026-12-15"), "2027-01-15");
    }

    #[test]
    fn recurrence_bare_monthly_clamps_day() {
        assert_eq!(advance_recurrence("monthly", "2026-01-31"), "2026-02-28");
    }

    #[test]
    fn recurrence_unknown_pattern_returns_same_date() {
        assert_eq!(
            advance_recurrence("garbage", "2026-03-23"),
            "2026-03-23"
        );
    }

    // ── ID generation ────────────────────────────────────────────────────

    #[test]
    fn id_generation_sequential() {
        let mut data = GtdData::empty();
        assert_eq!(data.next_task_id(), "t001");
        assert_eq!(data.next_task_id(), "t002");
        assert_eq!(data.next_task_id(), "t003");
        assert_eq!(data.next_date_id(), "d001");
        assert_eq!(data.next_date_id(), "d002");
    }

    // ── Auto-advance ─────────────────────────────────────────────────────

    #[test]
    fn auto_advance_skips_non_recurring() {
        let mut data = GtdData::empty();
        data.dates.push(KeyDate {
            id: "d001".into(),
            title: "One-time".into(),
            next_occurrence: "2020-01-01".into(),
            recurrence: None,
            notes: None,
        });
        let changed = data.auto_advance_dates();
        assert!(!changed);
        assert_eq!(data.dates[0].next_occurrence, "2020-01-01");
    }

    #[test]
    fn auto_advance_advances_past_dates() {
        let mut data = GtdData::empty();
        data.dates.push(KeyDate {
            id: "d001".into(),
            title: "Recurring".into(),
            next_occurrence: "2020-01-01".into(),
            recurrence: Some("biweekly".into()),
            notes: None,
        });
        let changed = data.auto_advance_dates();
        assert!(changed);
        assert!(data.dates[0].next_occurrence.as_str() >= today_str().as_str());
    }

    #[test]
    fn auto_advance_does_not_touch_future_dates() {
        let future = (today() + chrono::Duration::days(30))
            .format("%Y-%m-%d")
            .to_string();
        let mut data = GtdData::empty();
        data.dates.push(KeyDate {
            id: "d001".into(),
            title: "Future".into(),
            next_occurrence: future.clone(),
            recurrence: Some("biweekly".into()),
            notes: None,
        });
        let changed = data.auto_advance_dates();
        assert!(!changed);
        assert_eq!(data.dates[0].next_occurrence, future);
    }

    #[test]
    fn auto_advance_terminates_on_unrecognized_pattern() {
        let mut data = GtdData::empty();
        data.dates.push(KeyDate {
            id: "d001".into(),
            title: "Bad pattern".into(),
            next_occurrence: "2020-01-01".into(),
            recurrence: Some("garbage".into()),
            notes: None,
        });
        let changed = data.auto_advance_dates();
        assert!(!changed);
        assert_eq!(data.dates[0].next_occurrence, "2020-01-01");
    }

    // ── Data I/O ─────────────────────────────────────────────────────────

    #[test]
    fn load_nonexistent_returns_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nope.json");
        let data = load_data(&path);
        assert_eq!(data.tasks.len(), 0);
        assert_eq!(data.dates.len(), 0);
        assert_eq!(data.next_id.task, 1);
    }

    #[test]
    fn save_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.json");

        let mut data = GtdData::empty();
        data.tasks.push(Task {
            id: "t001".into(),
            title: "Test".into(),
            status: Status::Next,
            project: Some("proj".into()),
            due: Some("2026-04-01".into()),
            created: "2026-03-23".into(),
            completed: None,
            notes: Some("a note".into()),
            waiting_on: None,
        });
        data.dates.push(KeyDate {
            id: "d001".into(),
            title: "Date".into(),
            next_occurrence: "2026-04-01".into(),
            recurrence: Some("biweekly".into()),
            notes: Some("date note".into()),
        });
        save_data(&path, &data);

        let loaded = load_data(&path);
        assert_eq!(loaded.tasks.len(), 1);
        assert_eq!(loaded.tasks[0].title, "Test");
        assert_eq!(loaded.tasks[0].project.as_deref(), Some("proj"));
        assert_eq!(loaded.tasks[0].notes.as_deref(), Some("a note"));
        assert_eq!(loaded.dates.len(), 1);
        assert_eq!(loaded.dates[0].recurrence.as_deref(), Some("biweekly"));
    }

    #[test]
    fn save_creates_parent_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/deep/test.json");
        let data = GtdData::empty();
        save_data(&path, &data);
        assert!(path.exists());
    }

    // ── Status serde ─────────────────────────────────────────────────────

    #[test]
    fn status_serializes_lowercase() {
        let task = Task {
            id: "t001".into(),
            title: "X".into(),
            status: Status::Waiting,
            project: None,
            due: None,
            created: "2026-01-01".into(),
            completed: None,
            notes: None,
            waiting_on: None,
        };
        let json = serde_json::to_string(&task).unwrap();
        assert!(json.contains("\"waiting\""));
        assert!(!json.contains("\"Waiting\""));
    }

    #[test]
    fn status_deserializes_lowercase() {
        let json = r#"{"id":"t001","title":"X","status":"someday","project":null,"due":null,"created":"2026-01-01","completed":null,"notes":null,"waiting_on":null}"#;
        let task: Task = serde_json::from_str(json).unwrap();
        assert_eq!(task.status, Status::Someday);
    }

    // ── Find helpers ─────────────────────────────────────────────────────

    #[test]
    fn find_task_returns_none_for_missing() {
        let mut data = GtdData::empty();
        assert!(data.find_task_mut("t999").is_none());
    }

    #[test]
    fn find_date_returns_none_for_missing() {
        let mut data = GtdData::empty();
        assert!(data.find_date_mut("d999").is_none());
    }
}

// ── Main ─────────────────────────────────────────────────────────────────────

fn main() {
    let cli = Cli::parse();

    if cli.self_test {
        self_test();
        return;
    }

    let path = data_path();

    match cli.command {
        None => {
            eprintln!("No command provided. Run `gtd --help` for usage.");
            process::exit(1);
        }
        Some(Command::Add {
            title,
            status,
            project,
            due,
            notes,
            waiting_on,
        }) => cmd_add(&path, title, status, project, due, notes, waiting_on),
        Some(Command::Done { id }) => cmd_done(&path, &id),
        Some(Command::Drop { id }) => cmd_drop(&path, &id),
        Some(Command::Edit {
            id,
            title,
            status,
            project,
            due,
            notes,
            waiting_on,
        }) => cmd_edit(&path, &id, title, status, project, due, notes, waiting_on),
        Some(Command::Show { id }) => cmd_show(&path, &id),
        Some(Command::List {
            status,
            project,
            due_before,
            include_done,
        }) => cmd_list(&path, status, project, due_before, include_done),
        Some(Command::Inbox) => cmd_list(&path, Some(Status::Inbox), None, None, false),
        Some(Command::Triage { id, status }) => {
            cmd_edit(&path, &id, None, Some(status), None, None, None, None)
        }
        Some(Command::AddDate {
            title,
            next,
            recurrence,
            notes,
        }) => cmd_add_date(&path, title, next, recurrence, notes),
        Some(Command::AdvanceDate { id }) => cmd_advance_date(&path, &id),
        Some(Command::ListDates { within }) => cmd_list_dates(&path, within),
        Some(Command::View { mode }) => cmd_view(&path, mode),
    }
}
