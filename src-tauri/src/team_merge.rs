//! Deterministic three-way merge. Conflicting edits never silently win.
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

fn key(table: &str, row: &Value) -> Result<String, String> {
    let get = |k: &str| {
        row[k]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{table}: identificador inválido"))
    };
    if table == "task_labels" {
        Ok(format!("{}:{}", get("task_id")?, get("label_id")?))
    } else {
        Ok(get("id")?.to_owned())
    }
}
fn index<'a>(table: &str, data: &'a Value) -> Result<BTreeMap<String, &'a Value>, String> {
    let mut out = BTreeMap::new();
    for row in data
        .as_array()
        .ok_or_else(|| format!("{table}: lista inválida"))?
    {
        if out.insert(key(table, row)?, row).is_some() {
            return Err(format!("{table}: identificador duplicado"));
        }
    }
    Ok(out)
}
fn pick<'a>(
    b: Option<&'a Value>,
    l: Option<&'a Value>,
    r: Option<&'a Value>,
) -> Result<Option<&'a Value>, ()> {
    if l == r {
        Ok(l)
    } else if l == b {
        Ok(r)
    } else if r == b {
        Ok(l)
    } else {
        Err(())
    }
}
fn record(
    path: &str,
    b: Option<&Value>,
    l: Option<&Value>,
    r: Option<&Value>,
    conflicts: &mut Vec<String>,
    prefer: Option<&str>,
) -> Option<Value> {
    if let Ok(v) = pick(b, l, r) {
        return v.cloned();
    }
    // Delete vs edit and conflicting creations remain explicit conflicts.
    let (Some(b), Some(l), Some(r)) = (
        b.and_then(Value::as_object),
        l.and_then(Value::as_object),
        r.and_then(Value::as_object),
    ) else {
        conflicts.push(path.to_owned());
        return if prefer == Some("remote") {
            r.cloned()
        } else {
            l.cloned()
        };
    };
    let keys: BTreeSet<_> = b.keys().chain(l.keys()).chain(r.keys()).collect();
    let mut out = Map::new();
    for k in keys {
        match pick(b.get(k), l.get(k), r.get(k)) {
            Ok(Some(v)) => {
                out.insert(k.clone(), v.clone());
            }
            Ok(None) => {}
            Err(()) => {
                conflicts.push(format!("{path}.{k}"));
                if let Some(v) = if prefer == Some("remote") {
                    r.get(k)
                } else {
                    l.get(k)
                } {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Some(Value::Object(out))
}
pub fn merge(
    base: &Value,
    local: &Value,
    remote: &Value,
    tables: &[&str],
) -> Result<Value, Vec<String>> {
    merge_prefer(base, local, remote, tables, None)
}
pub fn merge_prefer(
    base: &Value,
    local: &Value,
    remote: &Value,
    tables: &[&str],
    prefer: Option<&str>,
) -> Result<Value, Vec<String>> {
    let mut out = local.clone();
    let mut conflicts = Vec::new();
    for table in tables {
        let (b, l, r) = match (
            index(table, &base[*table]),
            index(table, &local[*table]),
            index(table, &remote[*table]),
        ) {
            (Ok(b), Ok(l), Ok(r)) => (b, l, r),
            _ => return Err(vec![format!("{table}: datos incompatibles")]),
        };
        let ids: BTreeSet<_> = b.keys().chain(l.keys()).chain(r.keys()).collect();
        let mut rows = Vec::new();
        for id in ids {
            if let Some(v) = record(
                &format!("{table}/{id}"),
                b.get(id).copied(),
                l.get(id).copied(),
                r.get(id).copied(),
                &mut conflicts,
                prefer,
            ) {
                rows.push(v);
            }
        }
        out[*table] = Value::Array(rows);
    }
    out["project"] = record(
        "project",
        Some(&base["project"]),
        Some(&local["project"]),
        Some(&remote["project"]),
        &mut conflicts,
        prefer,
    )
    .unwrap_or(Value::Null);
    // Wiki and architecture are published together as one coherent artifact.
    match pick(
        base.get("analysis"),
        local.get("analysis"),
        remote.get("analysis"),
    ) {
        Ok(v) => out["analysis"] = v.cloned().unwrap_or(Value::Null),
        Err(()) => {
            conflicts.push("analysis (Wiki/Arquitectura)".into());
            if prefer == Some("remote") {
                out["analysis"] = remote["analysis"].clone();
            }
        }
    }
    if !conflicts.is_empty() && prefer.is_none() {
        return Err(conflicts);
    }
    // Concurrent task creation can allocate the same display number. Preserve local
    // numbers first and assign a fresh number to the incoming duplicate.
    if let Some(rows) = out["tasks"].as_array_mut() {
        let local_ids: BTreeSet<_> = local["tasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r["id"].as_str())
            .collect();
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by_key(|i| {
            !rows[*i]["id"]
                .as_str()
                .is_some_and(|id| local_ids.contains(id))
        });
        let mut max = rows
            .iter()
            .filter_map(|r| r["number"].as_i64())
            .max()
            .unwrap_or(0);
        let mut seen = BTreeSet::new();
        for i in order {
            let n = rows[i]["number"]
                .as_i64()
                .filter(|n| *n > 0)
                .ok_or_else(|| vec!["Número de tarea inválido".into()])?;
            if !seen.insert(n) {
                max = max
                    .checked_add(1)
                    .ok_or_else(|| vec!["Secuencia agotada".into()])?;
                rows[i]["number"] = Value::from(max);
                seen.insert(max);
            }
        }
    }
    Ok(out)
}
pub fn describe(previous: Option<&Value>, next: &Value, tables: &[&str]) -> String {
    let mut changes = Vec::new();
    for table in tables {
        let Ok(new) = index(table, &next[*table]) else {
            continue;
        };
        let old = previous
            .and_then(|v| index(table, &v[*table]).ok())
            .unwrap_or_default();
        let ids: BTreeSet<_> = old.keys().chain(new.keys()).collect();
        for id in ids {
            let a = old.get(id).copied();
            let b = new.get(id).copied();
            if a == b {
                continue;
            }
            let row = b.or(a).unwrap();
            let label = row["title"]
                .as_str()
                .or(row["name"].as_str())
                .or(row["login"].as_str())
                .unwrap_or(id);
            let label: String = label
                .chars()
                .filter(|c| !c.is_control())
                .take(100)
                .collect();
            let operation = match (a, b) {
                (None, Some(_)) => "creado".to_owned(),
                (Some(_), None) => "eliminado".to_owned(),
                (Some(a), Some(b)) => format!(
                    "actualizado ({})",
                    b.as_object()
                        .into_iter()
                        .flatten()
                        .filter(|(k, v)| a.get(*k) != Some(*v))
                        .map(|(k, _)| k.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                _ => continue,
            };
            changes.push(format!("- {table}: {label} — {operation}"));
        }
    }
    if previous.map(|p| &p["project"]) != Some(&next["project"]) {
        changes.push("- Datos del proyecto actualizados".into());
    }
    if previous.map(|p| &p["analysis"]) != Some(&next["analysis"]) {
        changes.push("- Wiki/Arquitectura actualizadas".into());
    }
    let count = changes.len();
    changes.truncate(60);
    if count > 60 {
        changes.push(format!("- {} cambios adicionales", count - 60));
    }
    format!(
        "formyx: sincronizar proyecto ({count} cambios)\n\n{}",
        changes.join("\n")
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn data(tasks: Value) -> Value {
        json!({"project":{},"tasks":tasks,"analysis":null})
    }
    #[test]
    fn independent_fields() {
        let b = data(json!([{"id":"a","number":1,"title":"A","status":"pending"}]));
        let mut l = b.clone();
        l["tasks"][0]["title"] = json!("B");
        let mut r = b.clone();
        r["tasks"][0]["status"] = json!("done");
        let m = merge(&b, &l, &r, &["tasks"]).unwrap();
        assert_eq!(m["tasks"][0]["title"], "B");
        assert_eq!(m["tasks"][0]["status"], "done");
    }
    #[test]
    fn same_field_conflicts() {
        let b = data(json!([{"id":"a","number":1,"title":"A"}]));
        let mut l = b.clone();
        l["tasks"][0]["title"] = json!("B");
        let mut r = b.clone();
        r["tasks"][0]["title"] = json!("C");
        assert_eq!(
            merge(&b, &l, &r, &["tasks"]).unwrap_err(),
            vec!["tasks/a.title".to_owned()]
        );
        assert!(merge(&b, &data(json!([])), &r, &["tasks"]).is_err());
    }
    #[test]
    fn resolution_preserves_other_fields() {
        let b = data(json!([{"id":"a","number":1,"title":"A","status":"pending"}]));
        let mut l = b.clone();
        l["tasks"][0]["title"] = json!("B");
        let mut r = b.clone();
        r["tasks"][0]["title"] = json!("C");
        r["tasks"][0]["status"] = json!("done");
        let m = merge_prefer(&b, &l, &r, &["tasks"], Some("local")).unwrap();
        assert_eq!(m["tasks"][0]["title"], "B");
        assert_eq!(m["tasks"][0]["status"], "done");
    }
    #[test]
    fn simultaneous_creation() {
        let b = data(json!([]));
        let l = data(json!([{"id":"a","number":1}]));
        let r = data(json!([{"id":"b","number":1}]));
        let m = merge(&b, &l, &r, &["tasks"]).unwrap();
        assert_eq!(m["tasks"][0]["number"], 1);
        assert_eq!(m["tasks"][1]["number"], 2);
    }
}
