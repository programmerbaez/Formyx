use crate::{
    database::Database,
    errors::{AppError, AppResult},
};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const ENGINE: &str = "static-tree-v2";

#[derive(Serialize, Deserialize)]
struct Graph {
    project: String,
    revision: String,
    wiki_generation: i64,
    engine: String,
    providers: Vec<Provider>,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    unavailable_relations: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Provider {
    id: String,
    available: bool,
    metadata: String,
}

#[derive(Serialize, Deserialize)]
struct Node {
    id: String,
    label: String,
    kind: String,
}

#[derive(Serialize, Deserialize)]
struct Edge {
    from: String,
    to: String,
    relation: String,
    evidence: String,
    confidence: f32,
}

fn mermaid_label(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "#quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', " ")
        .replace('\n', " ")
}

fn render_mermaid(graph: &Graph) -> String {
    let ids: HashMap<&str, String> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), format!("node{index}")))
        .collect();
    let mut output = String::from("graph TD\n");
    for (index, node) in graph.nodes.iter().enumerate() {
        output.push_str(&format!(
            "  node{index}[\"{}\"]\n",
            mermaid_label(&node.label)
        ));
    }
    for edge in &graph.edges {
        if let (Some(from), Some(to)) = (ids.get(edge.from.as_str()), ids.get(edge.to.as_str())) {
            output.push_str(&format!(
                "  {from} -->|{}| {to}\n",
                mermaid_label(&edge.relation)
            ));
        }
    }
    output
}

fn insert_edge(edges: &mut BTreeMap<(String, String, String), Edge>, edge: Edge) {
    edges
        .entry((edge.from.clone(), edge.to.clone(), edge.relation.clone()))
        .or_insert(edge);
}

fn load(db: &Database, project: &str, regenerate: bool) -> AppResult<(Graph, String)> {
    crate::wiki::scope_project(db, project)?;
    let active = db
        .with_connection(|connection| {
            Ok(connection
                .query_row(
                    "SELECT id,payload FROM wiki_generations WHERE project_id=?1 AND active=1",
                    [project],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?)
        })?
        .ok_or_else(|| AppError::new("architecture", "Primero genera la Wiki del proyecto."))?;

    let (generation_id, payload) = active;
    let wiki: crate::wiki::Generation = serde_json::from_str(&payload)
        .map_err(|_| AppError::new("architecture", "Wiki almacenada inválida."))?;
    if let Some(cached) = db.with_connection(|connection| {
        Ok(connection
            .query_row(
                "SELECT json_payload,mermaid FROM architecture_generations
                 WHERE project_id=?1 AND revision=?2 AND engine=?3",
                rusqlite::params![
                    project,
                    format!("{}:generation:{generation_id}", wiki.revision),
                    ENGINE
                ],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?)
    })? {
        if !regenerate {
            let graph = serde_json::from_str(&cached.0)
                .map_err(|_| AppError::new("architecture", "Arquitectura almacenada inválida."))?;
            return Ok((graph, cached.1));
        }
    }

    let mut nodes = vec![Node {
        id: "project".into(),
        label: project.into(),
        kind: "project".into(),
    }];
    let mut edges = BTreeMap::<(String, String, String), Edge>::new();
    let mut node_ids = BTreeSet::from(["project".to_owned()]);
    let mut directories = HashMap::<String, String>::new();
    for file in wiki.tree {
        let mut parent_id = "project".to_owned();
        let mut parent_path = String::new();
        let parts: Vec<&str> = file.path.split('/').collect();
        for part in parts.iter().take(parts.len().saturating_sub(1)) {
            if !parent_path.is_empty() {
                parent_path.push('/');
            }
            parent_path.push_str(part);
            let directory_id = format!("directory:{parent_path}");
            if !directories.contains_key(&parent_path) {
                if node_ids.insert(directory_id.clone()) {
                    nodes.push(Node {
                        id: directory_id.clone(),
                        label: (*part).into(),
                        kind: "directory".into(),
                    });
                }
                directories.insert(parent_path.clone(), directory_id.clone());
            }
            let current_id = directories.get(&parent_path).unwrap().clone();
            let edge = Edge {
                from: current_id.clone(),
                to: parent_id.clone(),
                relation: "directory-in-project".into(),
                evidence: parent_path.clone(),
                confidence: 1.0,
            };
            insert_edge(&mut edges, edge);
            parent_id = current_id;
        }

        let file_id = format!("file:{}", file.path);
        if node_ids.insert(file_id.clone()) {
            nodes.push(Node {
                id: file_id.clone(),
                label: file.path.clone(),
                kind: "file".into(),
            });
        }
        let language = file.language.clone();
        let language_id = format!("language:{}:{}", file.path, language);
        if node_ids.insert(language_id.clone()) {
            nodes.push(Node {
                id: language_id.clone(),
                label: language.clone(),
                kind: "language".into(),
            });
        }
        let edge = Edge {
            from: file_id.clone(),
            to: parent_id.clone(),
            relation: "file-in-directory".into(),
            evidence: file.path.clone(),
            confidence: 1.0,
        };
        insert_edge(&mut edges, edge);
        let edge = Edge {
            from: language_id,
            to: file_id.clone(),
            relation: "language-of-file".into(),
            evidence: format!("{} ({})", file.path, language),
            confidence: 1.0,
        };
        insert_edge(&mut edges, edge);
        for (index, symbol) in file.symbols.into_iter().enumerate() {
            let symbol_id = format!("symbol:{}:{index}", file.path);
            if node_ids.insert(symbol_id.clone()) {
                nodes.push(Node {
                    id: symbol_id.clone(),
                    label: format!("{} {}", symbol.kind, symbol.name),
                    kind: "symbol".into(),
                });
            }
            let edge = Edge {
                from: symbol_id,
                to: file_id.clone(),
                relation: "symbol-in-file".into(),
                evidence: format!("{}:{}", file.path, symbol.line),
                confidence: 1.0,
            };
            insert_edge(&mut edges, edge);
        }
    }

    let graph = Graph {
        project: project.into(),
        revision: format!("{}:generation:{generation_id}", wiki.revision),
        wiki_generation: generation_id,
        engine: ENGINE.into(),
        providers: vec![
            Provider {
                id: "local-static-analyzer".into(),
                available: true,
                metadata: "Offline; uses persisted Wiki tree".into(),
            },
            Provider {
                id: "DeepWiki-Open".into(),
                available: false,
                metadata: "Self-host required; no supported API".into(),
            },
            Provider {
                id: "GitDiagram".into(),
                available: false,
                metadata: "MCP client not integrated; no network request".into(),
            },
        ],
        nodes,
        edges: edges.into_values().collect(),
        unavailable_relations: vec![
            "imports".into(),
            "calls".into(),
            "API endpoints".into(),
            "database data flows".into(),
        ],
    };
    let mermaid = render_mermaid(&graph);
    let json = serde_json::to_string(&graph)
        .map_err(|error| AppError::new("architecture", &error.to_string()))?;
    db.with_connection(|connection| {
        connection.execute(
            "INSERT OR IGNORE INTO architecture_generations
             (project_id,revision,engine,json_payload,mermaid) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![project, graph.revision, ENGINE, json, mermaid],
        )?;
        Ok(())
    })?;
    Ok((graph, mermaid))
}

#[tauri::command]
pub fn architecture_get(
    db: tauri::State<'_, Database>,
    project: String,
) -> AppResult<serde_json::Value> {
    let (graph, mermaid) = load(db.inner(), &project, false)?;
    Ok(serde_json::json!({ "graph": graph, "mermaid": mermaid }))
}

#[tauri::command]
pub fn architecture_generate(
    db: tauri::State<'_, Database>,
    project: String,
) -> AppResult<serde_json::Value> {
    let (graph, mermaid) = load(db.inner(), &project, true)?;
    Ok(serde_json::json!({ "graph": graph, "mermaid": mermaid }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mermaid_uses_safe_identifiers_and_escapes_untrusted_labels() {
        let graph = Graph {
            project: "p".into(),
            revision: "sha".into(),
            wiki_generation: 1,
            engine: ENGINE.into(),
            providers: vec![],
            nodes: vec![Node {
                id: "file:src/evil".into(),
                label: "name\"]\n click".into(),
                kind: "file".into(),
            }],
            edges: vec![],
            unavailable_relations: vec![],
        };
        let mermaid = render_mermaid(&graph);
        assert!(mermaid.starts_with("graph TD\n  node0[\""));
        assert!(!mermaid.contains("\n click"));
        assert!(mermaid.contains("#quot;"));
    }

    #[test]
    fn edge_dedup_is_deterministic_relation_aware_and_preserves_cycles() {
        let edge = |from: &str, to: &str, relation: &str, evidence: &str| Edge {
            from: from.into(),
            to: to.into(),
            relation: relation.into(),
            evidence: evidence.into(),
            confidence: 1.0,
        };
        let mut edges = BTreeMap::new();
        insert_edge(&mut edges, edge("a", "b", "depends", "first"));
        insert_edge(&mut edges, edge("a", "b", "depends", "duplicate"));
        insert_edge(&mut edges, edge("a", "b", "imports", "other relation"));
        insert_edge(&mut edges, edge("b", "a", "depends", "cycle"));
        let ordered: Vec<_> = edges.into_values().collect();
        assert_eq!(ordered.len(), 3);
        assert_eq!(ordered[0].evidence, "first");
        assert_eq!(ordered[0].relation, "depends");
        assert_eq!(ordered[1].relation, "imports");
        assert_eq!(
            (ordered[2].from.as_str(), ordered[2].to.as_str()),
            ("b", "a")
        );

        let mut reverse = BTreeMap::new();
        insert_edge(&mut reverse, edge("b", "a", "depends", "cycle"));
        insert_edge(&mut reverse, edge("a", "b", "imports", "other relation"));
        insert_edge(&mut reverse, edge("a", "b", "depends", "first"));
        assert_eq!(
            ordered
                .iter()
                .map(|e| (&e.from, &e.to, &e.relation))
                .collect::<Vec<_>>(),
            reverse
                .values()
                .map(|e| (&e.from, &e.to, &e.relation))
                .collect::<Vec<_>>()
        );
    }
}

// Portable, project-independent graph tied to one Wiki generation.
pub(crate) fn export_shared(
    c: &rusqlite::Connection,
    project: &str,
    revision: &str,
    generation: i64,
) -> AppResult<Option<serde_json::Value>> {
    let payload:Option<String>=c.query_row("SELECT json_payload FROM architecture_generations WHERE project_id=?1 AND revision=?2 AND engine=?3",
        rusqlite::params![project,format!("{revision}:generation:{generation}"),ENGINE],|r|r.get(0)).optional()?;
    let Some(payload) = payload else {
        return Ok(None);
    };
    let mut graph: Graph = serde_json::from_str(&payload)
        .map_err(|_| AppError::new("architecture", "Grafo inválido"))?;
    graph.project = "project".into();
    graph.revision = revision.into();
    graph.wiki_generation = 0;
    for node in &mut graph.nodes {
        if node.id == "project" {
            node.label = "project".into();
        }
    }
    Ok(Some(serde_json::to_value(graph).map_err(|_| {
        AppError::new("architecture", "Grafo inválido")
    })?))
}
pub(crate) fn import_shared(
    c: &rusqlite::Connection,
    project: &str,
    revision: &str,
    generation: i64,
    payload: &serde_json::Value,
) -> AppResult<()> {
    let mut graph: Graph = serde_json::from_value(payload.clone())
        .map_err(|_| AppError::new("architecture", "Grafo compartido inválido"))?;
    if graph.engine != ENGINE
        || graph.revision != revision
        || graph.project != "project"
        || graph.wiki_generation != 0
        || graph.nodes.len() > 10000
        || graph.edges.len() > 20000
    {
        return Err(AppError::new(
            "architecture",
            "Grafo compartido incompatible",
        ));
    }
    let ids: BTreeSet<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
    let valid_kinds = ["project", "directory", "file", "language", "symbol"];
    let valid_relations = [
        "directory-in-project",
        "file-in-directory",
        "language-of-file",
        "symbol-in-file",
    ];
    if ids.len() != graph.nodes.len()
        || !ids.contains("project")
        || graph.nodes.iter().any(|n| {
            !valid_kinds.contains(&n.kind.as_str()) || n.id.len() > 4096 || n.label.len() > 4096
        })
        || graph.edges.iter().any(|e| {
            !ids.contains(e.from.as_str())
                || !ids.contains(e.to.as_str())
                || !valid_relations.contains(&e.relation.as_str())
                || !e.confidence.is_finite()
                || !(0.0..=1.0).contains(&e.confidence)
        })
    {
        return Err(AppError::new(
            "architecture",
            "Relaciones del grafo compartido inválidas",
        ));
    }
    graph.project = project.into();
    graph.wiki_generation = generation;
    graph.revision = format!("{revision}:generation:{generation}");
    for node in &mut graph.nodes {
        if node.id == "project" {
            node.label = project.into();
        }
    }
    let mermaid = render_mermaid(&graph);
    let payload = serde_json::to_string(&graph)
        .map_err(|_| AppError::new("architecture", "Grafo inválido"))?;
    c.execute("INSERT INTO architecture_generations(project_id,revision,engine,json_payload,mermaid) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(project_id,revision,engine) DO UPDATE SET json_payload=excluded.json_payload,mermaid=excluded.mermaid",
        rusqlite::params![project,graph.revision,ENGINE,payload,mermaid])?;
    Ok(())
}

#[cfg(test)]
mod shared_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn shared_graph_remaps_project_and_generation() {
        let c = rusqlite::Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE architecture_generations(project_id TEXT,revision TEXT,engine TEXT,json_payload TEXT,mermaid TEXT,PRIMARY KEY(project_id,revision,engine));").unwrap();
        let portable = json!({"project":"project","revision":"rev","wiki_generation":0,"engine":"static-tree-v2","providers":[],"nodes":[{"id":"project","label":"project","kind":"project"}],"edges":[],"unavailable_relations":[]});
        import_shared(&c, "local-project", "rev", 42, &portable).unwrap();
        let actual = export_shared(&c, "local-project", "rev", 42)
            .unwrap()
            .unwrap();
        assert_eq!(actual, portable);
        assert!(import_shared(&c, "local-project", "different", 42, &portable).is_err());
    }
}
