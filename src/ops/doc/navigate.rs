//! Document tree navigation: set/delete/move/update_matching and predicates.
//!
//! size-waiver: accepted single-domain bulk (policy #1408). Selector write
//! navigation and multi-match update share one unit; agent-facing predicate
//! error strings (#1725) live here; do not split for LOC alone.

use crate::selector;

fn value_type_name(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

/// Navigate to `segments` under `root`, optionally creating intermediate objects.
///
/// `op_context` is the plan/CLI op label used when a predicate or wildcard
/// appears as an intermediate segment (e.g. `"doc.delete"`, `"doc.set"`).
/// Intermediate failures must use the same `suggested_op` mapping as leaf
/// failures (#2133 / #2138); do not pass a shared multi-op string.
pub fn navigate_mut<'a>(
    root: &'a mut serde_json::Value,
    segments: &[selector::Segment],
    create: bool,
    op_context: &str,
) -> anyhow::Result<&'a mut serde_json::Value> {
    let mut current = root;
    for seg in segments {
        current = match seg {
            selector::Segment::Key(k) => {
                // Numeric dot-notation: if the current node is an array and
                // the key is a valid non-negative integer, treat it as an
                // array index (e.g. `env.0.value` → `env[0].value`). (#1288)
                if current.is_array() {
                    if let Ok(idx) = k.parse::<usize>() {
                        let len = current.as_array().map_or(0, |a| a.len());
                        current.get_mut(idx).ok_or_else(|| {
                            anyhow::Error::new(crate::exit::InvalidInputError {
                                msg: format!(
                                    "array index {idx} out of bounds (length {len}) at '{k}'"
                                ),
                            })
                        })?
                    } else {
                        // Multi-document YAML / top-level arrays: bare keys need an
                        // index first (parity with set_at_path / query_get; fixrealloop).
                        return Err(anyhow::Error::new(crate::exit::TypeErrorError {
                            msg: format!(
                                "parent is an array, not an object (for multi-document YAML or \
                                 top-level arrays, address a document/element with an index first, \
                                 e.g. 0.{k} or [0].{k})"
                            ),
                        }));
                    }
                } else {
                    if create {
                        // Convert null or non-object intermediates to an empty
                        // object so child keys can be created.
                        if current.is_null() {
                            *current = serde_json::Value::Object(serde_json::Map::new());
                        } else if !current.is_object() {
                            // `k` is the child we cannot create. `current` is
                            // the parent (the number at `a` for selector `a.b`).
                            return Err(anyhow::Error::new(crate::exit::TypeErrorError {
                                msg: format!(
                                    "cannot create key '{k}': parent is a {}",
                                    value_type_name(current)
                                ),
                            }));
                        }
                        let needs_create = match current.as_object() {
                            Some(obj) => !obj.contains_key(k.as_str()),
                            None => false,
                        };
                        if needs_create {
                            current
                                .as_object_mut()
                                .ok_or_else(|| {
                                    anyhow::Error::new(crate::exit::TypeErrorError {
                                        msg: format!("not an object at key '{k}'"),
                                    })
                                })?
                                .insert(
                                    k.clone(),
                                    serde_json::Value::Object(serde_json::Map::new()),
                                );
                        }
                    }
                    if current.get(k.as_str()).is_none() {
                        return Err(no_match_missing_key(
                            current,
                            k,
                            format!("key not found: {k}"),
                        ));
                    }
                    current.get_mut(k.as_str()).expect("present after get")
                }
            }
            selector::Segment::Index(i) => current.get_mut(*i).ok_or_else(|| {
                anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: format!("index out of bounds: {i}"),
                })
            })?,
            _ => {
                return Err(write_nav_predicate_error(op_context));
            }
        };
    }
    Ok(current)
}

/// Returns the parent path and the final segment (for use by set/delete/move).
fn split_last(segments: &[selector::Segment]) -> (&[selector::Segment], &selector::Segment) {
    let (parent, last) = segments.split_at(segments.len() - 1);
    (parent, &last[0])
}

/// Array index from `Index(n)` or numeric `Key("n")`. Object key `"1"` stays
/// a key unless the parent is an array (#2472).
fn array_index_of(seg: &selector::Segment) -> Option<usize> {
    match seg {
        selector::Segment::Index(i) => Some(*i),
        selector::Segment::Key(k) => k.parse::<usize>().ok(),
        _ => None,
    }
}

/// Set a value at the location described by `segments`.  Navigates to the
/// parent (creating intermediate keys when needed) and inserts the value at
/// the final Key or Index segment.
pub fn set_at_path(
    root: &mut serde_json::Value,
    segments: &[selector::Segment],
    value: serde_json::Value,
) -> anyhow::Result<()> {
    // `.`, ``, and `/` parse to no segments. Same root as `doc keys FILE .`.
    if segments.is_empty() {
        *root = value;
        return Ok(());
    }
    let (parent_path, last) = split_last(segments);
    let parent = navigate_mut(root, parent_path, true, "doc.set")?;

    // Convert null parent (e.g. empty YAML parsed to null) to an empty
    // object so `doc set` works on empty documents.
    if parent.is_null() && matches!(last, selector::Segment::Key(_)) {
        *parent = serde_json::Value::Object(serde_json::Map::new());
    }

    match last {
        selector::Segment::Key(k) => {
            // Numeric dot-notation on arrays (#1288).
            if parent.is_array()
                && let Ok(idx) = k.parse::<usize>()
            {
                let arr = parent.as_array_mut().expect("guarded by is_array()");
                if idx < arr.len() {
                    arr[idx] = value;
                } else {
                    return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                        msg: format!(
                            "array index {} out of bounds (length {}) at '{}'",
                            idx,
                            arr.len(),
                            k
                        ),
                    }));
                }
                return Ok(());
            }
            // Capture type before mut borrow for the error path (multi-doc array root).
            reject_blank_object_key(k, "doc.set")?;
            let parent_kind = value_type_name(parent);
            parent
                .as_object_mut()
                .ok_or_else(|| {
                    // Multi-document YAML is modeled as a top-level array; agents
                    // often try `doc set multi.yaml key val` without a doc index.
                    let msg = if parent_kind == "array" {
                        format!(
                            "parent is an array, not an object (for multi-document YAML or \
                             top-level arrays, address a document/element with an index first, \
                             e.g. 0.{k} or [0].{k})"
                        )
                    } else {
                        format!("parent is not an object (found {parent_kind})")
                    };
                    anyhow::Error::new(crate::exit::TypeErrorError { msg })
                })?
                .insert(k.clone(), value);
        }
        selector::Segment::Index(i) => {
            let arr = parent.as_array_mut().ok_or_else(|| {
                anyhow::Error::new(crate::exit::TypeErrorError {
                    msg: "parent is not an array".into(),
                })
            })?;
            if *i < arr.len() {
                arr[*i] = value;
            } else {
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: format!("index {} out of bounds (len {})", i, arr.len()),
                }));
            }
        }
        _ => {
            return Err(write_nav_predicate_error("doc.set/doc.ensure"));
        }
    }
    Ok(())
}

/// Agent-facing message when a single-path write op receives a predicate/wildcard
/// selector (#1725). Points at the right multi-match alternative and index form.
fn write_nav_predicate_msg(op_context: &str) -> String {
    // Match exact op labels, not substrings of multi-op compound strings.
    // Intermediate navigation must pass the leaf op (#2138).
    let alt = if op_context.starts_with("doc.move") || op_context.starts_with("doc.delete_where") {
        "Use a concrete index/key path (e.g. items.0.val), not wildcards or predicates"
    } else if op_context == "doc.delete" || op_context.starts_with("doc.delete ") {
        "Use: doc delete-where <file> <array-selector> --predicate key=value for filtered \
         array deletes, or a concrete index path such as items.0"
    } else {
        "Use: doc update <file> 'items[id=b].val' <value> for multi-match writes, \
         or a concrete index path such as items.0.val"
    };
    format!(
        "selector uses wildcard/predicate, which is not valid for {op_context} \
         (single path only). {alt}"
    )
}

/// Plan serde name for agent JSON `suggested_op` when a multi-match alternative exists (#2133).
///
/// Intermediate and leaf failures must use the same mapping (#2138): pass an
/// op-specific context into [`navigate_mut`], never a multi-op compound string.
fn write_nav_suggested_op(op_context: &str) -> Option<&'static str> {
    if op_context == "doc.delete" || op_context.starts_with("doc.delete ") {
        Some("doc.delete_where")
    } else if op_context.starts_with("doc.move") || op_context.starts_with("doc.delete_where") {
        // Move has no multi-match sibling; delete_where is already the multi-match
        // delete (intermediate predicate on its array path is just invalid).
        None
    } else {
        // doc.set / doc.ensure / merge / append / prepend: point at multi-match update.
        Some("doc.update")
    }
}

/// Soft no-match for a missing object key, with a sibling-key did-you-mean.
fn no_match_missing_key(parent: &serde_json::Value, key: &str, msg: String) -> anyhow::Error {
    anyhow::Error::new(crate::exit::NoMatchError {
        msg: super::query::with_similar_object_key_hint(msg, parent, key),
    })
}

/// Fail-closed predicate/wildcard error with optional machine-stable `suggested_op` (#2133).
pub(super) fn write_nav_predicate_error(op_context: &str) -> anyhow::Error {
    let msg = write_nav_predicate_msg(op_context);
    match write_nav_suggested_op(op_context) {
        Some(suggested_op) => {
            anyhow::Error::new(crate::exit::InvalidInputHintError { msg, suggested_op })
        }
        None => anyhow::Error::new(crate::exit::InvalidInputError { msg }),
    }
}

/// Delete the value at the given selector path. Returns `true` if
/// something was removed, `false` if the path did not exist.
pub fn delete_at_selector(
    root: &mut serde_json::Value,
    segments: &[selector::Segment],
) -> anyhow::Result<bool> {
    if segments.is_empty() {
        return Ok(false);
    }
    let (parent_path, last) = split_last(segments);
    // Soft no-match only when a key is missing. Type/invalid errors (e.g. bare
    // key under multi-doc array root, nested metadata.name) must propagate so
    // agents get type_error instead of silent "already gone".
    let parent = match navigate_mut(root, parent_path, false, "doc.delete") {
        Ok(p) => p,
        Err(e) if crate::exit::is_no_match(&e) => return Ok(false),
        Err(e) => return Err(e),
    };
    match last {
        selector::Segment::Key(k) => {
            // Numeric dot-notation on arrays (#1288).
            if parent.is_array()
                && let Ok(idx) = k.parse::<usize>()
            {
                if let Some(arr) = parent.as_array_mut()
                    && idx < arr.len()
                {
                    arr.remove(idx);
                    return Ok(true);
                }
                return Ok(false);
            }
            if let Some(obj) = parent.as_object_mut() {
                Ok(obj.remove(k.as_str()).is_some())
            } else if parent.is_array() {
                // Soft false would look like "key absent" on multi-doc roots.
                Err(anyhow::Error::new(crate::exit::TypeErrorError {
                    msg: format!(
                        "parent is an array, not an object (for multi-document YAML or \
                         top-level arrays, address a document/element with an index first, \
                         e.g. 0.{k} or [0].{k})"
                    ),
                }))
            } else {
                Ok(false)
            }
        }
        selector::Segment::Index(i) => {
            if let Some(arr) = parent.as_array_mut() {
                if *i < arr.len() {
                    arr.remove(*i);
                    Ok(true)
                } else {
                    Ok(false)
                }
            } else {
                Ok(false)
            }
        }
        _ => Err(write_nav_predicate_error("doc.delete")),
    }
}

/// Parse a `key=value` predicate and remove matching items from the array
/// at `segments`. Returns the number of items removed.
///
/// Predicate keys support dotted paths (e.g. `settings.theme=dark`) for
/// nested field matching. For simple (non-object) arrays, use `_=value`,
/// `.=value`, or `value=value` to match against the element value itself.
/// The `value=` form is accepted because agents often emit that name
/// (LLM prior) instead of `.` / `_` (fixrealloop).
pub fn delete_where(
    root: &mut serde_json::Value,
    segments: &[selector::Segment],
    predicate: &str,
) -> anyhow::Result<usize> {
    let (raw_key, op, raw_val) = selector::split_predicate(predicate)
        .map_err(|e| anyhow::Error::new(crate::exit::InvalidInputError { msg: e }))?
        .ok_or_else(|| {
            anyhow::Error::new(crate::exit::InvalidInputError {
                msg: "predicate must be in key=value format".into(),
            })
        })?;
    let pred_key = raw_key.trim();
    if pred_key.is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "predicate key is empty; expected key=value format".into(),
        }));
    }
    if op == selector::PredicateOp::Eq && raw_val.starts_with('=') {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "predicate uses '==' but only '=' is supported; use key=value format".into(),
        }));
    }
    let pred_val = raw_val.trim();

    // Intermediate predicate on the array path has no multi-match sibling
    // (caller is already delete_where); omit suggested_op via move-style map.
    let target = navigate_mut(root, segments, false, "doc.delete_where")?;
    let arr = target.as_array_mut().ok_or_else(|| {
        anyhow::Error::new(crate::exit::TypeErrorError {
            msg: "selector does not point to an array".into(),
        })
    })?;

    let before_len = arr.len();
    let hits: Result<Vec<bool>, _> = arr
        .iter()
        .map(|item| {
            if pred_key == "_" || pred_key == "." {
                selector::value_matches(item, op.clone(), pred_val)
            } else if pred_key == "value" {
                if let Some(field) = item.get("value") {
                    selector::value_matches(field, op.clone(), pred_val)
                } else if item.is_object() {
                    Ok(false)
                } else {
                    selector::value_matches(item, op.clone(), pred_val)
                }
            } else {
                selector::item_matches_predicate(item, pred_key, op.clone(), pred_val)
            }
        })
        .collect();
    let hits = hits?;
    let mut i = 0;
    arr.retain(|_| {
        let drop = hits[i];
        i += 1;
        !drop
    });
    Ok(before_len - arr.len())
}

/// Move a value from one path to another within the same document.
/// Removes the value at `from_segments` and inserts it at `to_segments`.
pub fn move_at_path(
    root: &mut serde_json::Value,
    from_segments: &[selector::Segment],
    to_segments: &[selector::Segment],
) -> anyhow::Result<()> {
    if from_segments.is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "empty from selector".into(),
        }));
    }
    if to_segments.is_empty() {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "empty to selector".into(),
        }));
    }

    // Same path: no-op. On an array, `[0]`, `0`, and `00` are one slot.
    // On an object, `"01"` is not `[1]`.
    if paths_match(root, from_segments, to_segments) {
        return Ok(());
    }

    // Reject moving a path into its own descendant (would silently destroy data).
    // Mixed notation (`items[0]`, `items.0`, `items.00`) is still the same prefix.
    if to_segments.len() > from_segments.len()
        && paths_match(root, &to_segments[..from_segments.len()], from_segments)
    {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "cannot move a path into its own descendant: destination is under source".into(),
        }));
    }

    let (from_parent, from_last) = split_last(from_segments);
    let (to_parent, to_last) = split_last(to_segments);

    // Intra-array move: source and destination share the same parent array.
    // Use remove-then-insert so index arithmetic stays correct (#1196).
    // Numeric Key("1") is an index only when that parent is an array (#2472).
    // `rows[0]`, `rows.0`, and `rows.00` are that same parent.
    if paths_match(root, from_parent, to_parent)
        && let (Some(fi), Some(ti)) = (array_index_of(from_last), array_index_of(to_last))
    {
        let parent = navigate_mut(root, from_parent, false, "doc.move")?;
        if let Some(arr) = parent.as_array_mut() {
            if fi >= arr.len() {
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: format!("source index {fi} out of bounds"),
                }));
            }
            if ti >= arr.len() {
                return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                    msg: format!("target index {ti} out of bounds"),
                }));
            }
            let val = arr.remove(fi);
            let insert_at = ti.min(arr.len());
            arr.insert(insert_at, val);
            return Ok(());
        }
    }

    // Cross-container move: clone-insert-remove so the tree is not mutated
    // if destination insertion fails (#1183).
    let cloned = {
        let parent = navigate_mut(root, from_parent, false, "doc.move")?;
        match from_last {
            selector::Segment::Key(k) => {
                // Numeric dot-notation on arrays (#1288).
                if parent.is_array() {
                    if let Ok(idx) = k.parse::<usize>() {
                        let arr = parent.as_array().ok_or_else(|| {
                            anyhow::Error::new(crate::exit::TypeErrorError {
                                msg: "source parent is not an array".into(),
                            })
                        })?;
                        if idx < arr.len() {
                            arr[idx].clone()
                        } else {
                            return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                                msg: format!("source index {idx} out of bounds"),
                            }));
                        }
                    } else {
                        // Multi-doc / top-level array: bare key is type_error with
                        // index hint (parity with delete/append/update; fixrealloop).
                        return Err(anyhow::Error::new(crate::exit::TypeErrorError {
                            msg: format!(
                                "parent is an array, not an object (for multi-document YAML or \
                                 top-level arrays, address a document/element with an index first, \
                                 e.g. 0.{k} or [0].{k})"
                            ),
                        }));
                    }
                } else {
                    match parent.as_object().and_then(|obj| obj.get(k.as_str())) {
                        Some(v) => v.clone(),
                        None => {
                            return Err(no_match_missing_key(
                                parent,
                                k,
                                format!("source key '{k}' not found"),
                            ));
                        }
                    }
                }
            }
            selector::Segment::Index(i) => {
                let arr = parent.as_array().ok_or_else(|| {
                    anyhow::Error::new(crate::exit::TypeErrorError {
                        msg: "source parent is not an array".into(),
                    })
                })?;
                if *i < arr.len() {
                    arr[*i].clone()
                } else {
                    return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                        msg: format!("source index {i} out of bounds"),
                    }));
                }
            }
            _ => {
                return Err(write_nav_predicate_error("doc.move (from)"));
            }
        }
    };

    // Index of an array splice, so source removal can follow the shift.
    let mut spliced_at: Option<usize> = None;

    // Insert clone at destination path (creates intermediate objects).
    {
        let parent = navigate_mut(root, to_parent, true, "doc.move")?;
        match to_last {
            selector::Segment::Key(k) => {
                // Numeric dot-notation on arrays (#1288).
                if parent.is_array() {
                    if let Ok(idx) = k.parse::<usize>() {
                        let arr = parent.as_array_mut().ok_or_else(|| {
                            anyhow::Error::new(crate::exit::TypeErrorError {
                                msg: "target parent is not an array".into(),
                            })
                        })?;
                        if idx <= arr.len() {
                            arr.insert(idx, cloned);
                            spliced_at = Some(idx);
                        } else {
                            return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                                msg: format!("target index {idx} out of bounds"),
                            }));
                        }
                    } else {
                        // Multi-doc / top-level array: bare target key needs an index.
                        return Err(anyhow::Error::new(crate::exit::TypeErrorError {
                            msg: format!(
                                "parent is an array, not an object (for multi-document YAML or \
                                 top-level arrays, address a document/element with an index first, \
                                 e.g. 0.{k} or [0].{k})"
                            ),
                        }));
                    }
                } else {
                    reject_blank_object_key(k, "doc.move")?;
                    let obj = parent.as_object_mut().ok_or_else(|| {
                        anyhow::Error::new(crate::exit::TypeErrorError {
                            msg: "target parent is not an object".into(),
                        })
                    })?;
                    // A sibling key already holds a value. Replacing it would
                    // drop that value with no signal. File rename refuses the
                    // same way.
                    if obj.contains_key(k.as_str()) {
                        return Err(anyhow::Error::new(crate::exit::AlreadyExistsError {
                            msg: format!(
                                "destination already exists: {}",
                                selector_display(to_segments)
                            ),
                        }));
                    }
                    obj.insert(k.clone(), cloned);
                }
            }
            selector::Segment::Index(i) => {
                let arr = parent.as_array_mut().ok_or_else(|| {
                    anyhow::Error::new(crate::exit::TypeErrorError {
                        msg: "target parent is not an array".into(),
                    })
                })?;
                if *i <= arr.len() {
                    arr.insert(*i, cloned);
                    spliced_at = Some(*i);
                } else {
                    return Err(anyhow::Error::new(crate::exit::InvalidInputError {
                        msg: format!("target index {i} out of bounds"),
                    }));
                }
            }
            _ => {
                return Err(write_nav_predicate_error("doc.move (to)"));
            }
        }
    }

    // Destination insert succeeded; now remove from source.
    // An insert into an ancestor array shifts later indexes. Follow that
    // shift so removal does not edit the sibling that slid into the old slot.
    let adjusted;
    let (from_parent, from_last) = if let Some(at) = spliced_at {
        adjusted = bump_source_after_insert(from_segments, to_parent, at);
        split_last(&adjusted)
    } else {
        (from_parent, from_last)
    };
    {
        let parent = navigate_mut(root, from_parent, false, "doc.move")?;
        match from_last {
            selector::Segment::Key(k) => {
                // Numeric dot-notation on arrays (#1288).
                if parent.is_array() {
                    if let Ok(idx) = k.parse::<usize>()
                        && let Some(arr) = parent.as_array_mut()
                        && idx < arr.len()
                    {
                        arr.remove(idx);
                    }
                } else {
                    parent
                        .as_object_mut()
                        .and_then(|obj| obj.remove(k.as_str()));
                }
            }
            selector::Segment::Index(i) => {
                let arr = parent.as_array_mut().ok_or_else(|| {
                    anyhow::Error::new(crate::exit::TypeErrorError {
                        msg: "source parent is not an array".into(),
                    })
                })?;
                arr.remove(*i);
            }
            _ => {
                return Err(write_nav_predicate_error("doc.move (remove source)"));
            }
        }
    }

    Ok(())
}

fn child_at<'a>(
    current: &'a serde_json::Value,
    seg: &selector::Segment,
) -> Option<&'a serde_json::Value> {
    match seg {
        selector::Segment::Index(i) => current.get(*i),
        selector::Segment::Key(k) => {
            if current.is_array() {
                let i = k.parse::<usize>().ok()?;
                current.get(i)
            } else {
                current.get(k.as_str())
            }
        }
        _ => None,
    }
}

/// Whether two segments name the same child of `current`.
///
/// An array accepts every numeric spelling (`0`, `00`, `[0]`). An object
/// matches `Index(n)` only to the canonical key `n`, so `"01"` stays its
/// own key.
fn slots_same(current: &serde_json::Value, a: &selector::Segment, b: &selector::Segment) -> bool {
    if current.is_array() {
        return array_index_of(a).is_some() && array_index_of(a) == array_index_of(b);
    }
    match (a, b) {
        (selector::Segment::Key(x), selector::Segment::Key(y)) => x == y,
        (selector::Segment::Index(x), selector::Segment::Index(y)) => x == y,
        (selector::Segment::Index(i), selector::Segment::Key(k))
        | (selector::Segment::Key(k), selector::Segment::Index(i)) => k == &i.to_string(),
        _ => false,
    }
}

fn paths_match(
    root: &serde_json::Value,
    left: &[selector::Segment],
    right: &[selector::Segment],
) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut current = root;
    for (i, (a, b)) in left.iter().zip(right).enumerate() {
        if !slots_same(current, a, b) {
            return false;
        }
        if i + 1 == left.len() {
            return true;
        }
        match child_at(current, a) {
            Some(next) => current = next,
            None => return false,
        }
    }
    true
}

/// `Index(0)` and numeric `Key("0")` name the same array slot. Two object
/// keys stay distinct (`"1"` is not `"01"`).
fn same_array_slot(a: &selector::Segment, b: &selector::Segment) -> bool {
    let either_index =
        matches!(a, selector::Segment::Index(_)) || matches!(b, selector::Segment::Index(_));
    if either_index {
        return array_index_of(a).is_some() && array_index_of(a) == array_index_of(b);
    }
    a == b
}

fn bump_source_after_insert(
    from: &[selector::Segment],
    array_parent: &[selector::Segment],
    inserted_at: usize,
) -> Vec<selector::Segment> {
    let mut out = from.to_vec();
    if out.len() <= array_parent.len() {
        return out;
    }
    let prefix_matches = out[..array_parent.len()]
        .iter()
        .zip(array_parent)
        .all(|(a, b)| same_array_slot(a, b));
    if !prefix_matches {
        return out;
    }
    let Some(i) = array_index_of(&out[array_parent.len()]) else {
        return out;
    };
    if i >= inserted_at {
        match &mut out[array_parent.len()] {
            selector::Segment::Index(n) => *n = i + 1,
            selector::Segment::Key(k) => *k = (i + 1).to_string(),
            _ => {}
        }
    }
    out
}

fn selector_display(segments: &[selector::Segment]) -> String {
    let mut out = String::new();
    for seg in segments {
        match seg {
            selector::Segment::Key(k) => {
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(k);
            }
            selector::Segment::Index(i) => {
                out.push('[');
                out.push_str(&i.to_string());
                out.push(']');
            }
            selector::Segment::Wildcard => out.push_str("[*]"),
            selector::Segment::Predicate { key, .. } => {
                out.push('[');
                out.push_str(key);
                out.push_str("=...]");
            }
        }
    }
    out
}

pub(crate) fn reject_blank_object_key(k: &str, op: &str) -> anyhow::Result<()> {
    if crate::containment::is_blank_text(k) {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: format!("{op}: object key must not be empty or whitespace-only"),
        }));
    }
    Ok(())
}

/// Refuse overlays that wipe or inject blank keys.
///
/// `[]` replaces a non-object (`deep_merge`), so it is invalid.
/// `{}` is a no-op object merge and is accepted. Blank object keys
/// are rejected at every depth, capped by [`MAX_MERGE_DEPTH`].
pub(crate) fn reject_blank_merge_overlay(value: &serde_json::Value) -> anyhow::Result<()> {
    reject_blank_merge_overlay_inner(value, 0)
}

fn reject_blank_merge_overlay_inner(value: &serde_json::Value, depth: usize) -> anyhow::Result<()> {
    if depth >= MAX_MERGE_DEPTH {
        return Err(anyhow::Error::new(crate::exit::InvalidInputError {
            msg: "doc merge overlay exceeds maximum nesting depth".into(),
        }));
    }
    match value {
        serde_json::Value::String(s) if crate::containment::is_blank_text(s) && depth == 0 => {
            Err(anyhow::Error::new(crate::exit::InvalidInputError {
                msg: "doc merge overlay must not be empty or whitespace-only".into(),
            }))
        }
        serde_json::Value::Array(items) if items.is_empty() && depth == 0 => {
            Err(anyhow::Error::new(crate::exit::InvalidInputError {
                msg: "doc merge overlay must not be an empty array".into(),
            }))
        }
        serde_json::Value::Null if depth == 0 => {
            Err(anyhow::Error::new(crate::exit::InvalidInputError {
                msg: "doc merge overlay must not be null".into(),
            }))
        }
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                reject_blank_object_key(k, "doc.merge")?;
                reject_blank_merge_overlay_inner(v, depth + 1)?;
            }
            Ok(())
        }
        serde_json::Value::Array(items) => {
            for item in items {
                reject_blank_merge_overlay_inner(item, depth + 1)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

pub(crate) const MAX_MERGE_DEPTH: usize = 128;

pub fn deep_merge(base: &mut serde_json::Value, other: &serde_json::Value) {
    deep_merge_inner(base, other, 0);
}

fn deep_merge_inner(base: &mut serde_json::Value, other: &serde_json::Value, depth: usize) {
    if depth >= MAX_MERGE_DEPTH {
        *base = other.clone();
        return;
    }
    if let (Some(base_map), Some(other_map)) = (base.as_object_mut(), other.as_object()) {
        for (key, value) in other_map {
            let entry = base_map
                .entry(key.clone())
                .or_insert(serde_json::Value::Null);
            deep_merge_inner(entry, value, depth + 1);
        }
    } else {
        *base = other.clone();
    }
}

pub fn update_matching(
    value: &mut serde_json::Value,
    segments: &[selector::Segment],
    new_val: &serde_json::Value,
) -> anyhow::Result<usize> {
    if segments.is_empty() {
        *value = new_val.clone();
        return Ok(1);
    }
    let first = &segments[0];
    let rest = &segments[1..];
    match first {
        selector::Segment::Key(k) => {
            if let Some(child) = value.get_mut(k.as_str()) {
                update_matching(child, rest, new_val)
            } else if value.is_array() {
                // Numeric dot-notation (#1288).
                if let Ok(idx) = k.parse::<usize>()
                    && let Some(child) = value.get_mut(idx)
                {
                    return update_matching(child, rest, new_val);
                }
                Ok(0)
            } else {
                Ok(0)
            }
        }
        selector::Segment::Index(i) => {
            if let Some(child) = value.get_mut(*i) {
                update_matching(child, rest, new_val)
            } else {
                Ok(0)
            }
        }
        selector::Segment::Wildcard => {
            let mut count = 0;
            if let Some(arr) = value.as_array_mut() {
                for item in arr.iter_mut() {
                    count += update_matching(item, rest, new_val)?;
                }
            } else if let Some(obj) = value.as_object_mut() {
                for item in obj.values_mut() {
                    count += update_matching(item, rest, new_val)?;
                }
            }
            Ok(count)
        }
        selector::Segment::Predicate {
            key,
            op,
            value: pred_val,
        } => update_matching_predicate(value, key, op.clone(), pred_val, rest, new_val),
    }
}

fn update_matching_predicate(
    value: &mut serde_json::Value,
    key: &str,
    op: selector::PredicateOp,
    pred_val: &str,
    rest: &[selector::Segment],
    new_val: &serde_json::Value,
) -> anyhow::Result<usize> {
    if value.is_array() {
        let idxs: Result<Vec<usize>, _> = value
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(i, item)| {
                match selector::item_matches_predicate(item, key, op.clone(), pred_val) {
                    Ok(true) => Some(Ok(i)),
                    Ok(false) => None,
                    Err(e) => Some(Err(e)),
                }
            })
            .collect();
        let idxs = idxs?;
        let mut count = 0;
        if let Some(arr) = value.as_array_mut() {
            for i in idxs {
                count += update_matching(&mut arr[i], rest, new_val)?;
            }
        }
        return Ok(count);
    }

    if !value.is_object() {
        return Ok(0);
    }

    let test_self = selector::eval::predicate_tests_object_self(value, key);
    let iterate = selector::eval::object_has_container_children(value);
    let mut count = 0;
    if test_self && selector::item_matches_predicate(value, key, op.clone(), pred_val)? {
        count += update_matching(value, rest, new_val)?;
        if rest.is_empty() {
            return Ok(count);
        }
    }
    if iterate {
        let child_keys: Result<Vec<String>, _> = value
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, v)| v.is_object() || v.is_array())
            .filter_map(|(k, v)| {
                match selector::item_matches_predicate(v, key, op.clone(), pred_val) {
                    Ok(true) => Some(Ok(k.clone())),
                    Ok(false) => None,
                    Err(e) => Some(Err(e)),
                }
            })
            .collect();
        for k in child_keys? {
            if let Some(child) = value.get_mut(&k) {
                count += update_matching(child, rest, new_val)?;
            }
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn segs(path: &str) -> Vec<selector::Segment> {
        selector::parse(path).unwrap()
    }

    #[test]
    fn navigate_mut_key() {
        let mut root = json!({"a": {"b": 1}});
        let val = navigate_mut(&mut root, &segs("a.b"), false, "doc.set").unwrap();
        assert_eq!(val, &json!(1));
    }

    #[test]
    fn navigate_mut_index() {
        let mut root = json!({"items": [10, 20, 30]});
        let val = navigate_mut(&mut root, &segs("items[1]"), false, "doc.set").unwrap();
        assert_eq!(val, &json!(20));
    }

    #[test]
    fn navigate_mut_missing_key_errors() {
        let mut root = json!({"a": 1});
        let result = navigate_mut(&mut root, &segs("b"), false, "doc.set");
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        assert!(result.unwrap_err().to_string().contains("key not found"));
    }

    #[test]
    fn navigate_mut_create_intermediate() {
        let mut root = json!({"a": {}});
        let val = navigate_mut(&mut root, &segs("a.b"), true, "doc.set").unwrap();
        assert!(val.is_object(), "should create intermediate object");
    }

    #[test]
    fn set_at_path_regex_predicate_uses_same_update_hint() {
        let mut root = json!({"deps":[{"name":"@scope/a","version":"1"}]});
        let err = set_at_path(
            &mut root,
            &segs(r"deps[name=/^@scope\//].version"),
            json!("9"),
        )
        .unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("doc update") && msg.contains("wildcard/predicate"),
            "regex predicate on doc set must stay on the update hint: {msg}"
        );
    }

    #[test]
    fn set_at_path_predicate_errors_with_update_hint() {
        let mut root = json!({"items":[{"id":"a","val":1}]});
        let err = set_at_path(&mut root, &segs("items[id=a].val"), json!(9)).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("doc update") && msg.contains("wildcard/predicate"),
            "got: {msg}"
        );
        assert_eq!(
            crate::exit::suggested_op_from_error(&err),
            Some("doc.update"),
            "predicate on set must expose suggested_op doc.update (#2133)"
        );
    }

    #[test]
    fn delete_at_path_predicate_suggests_delete_where() {
        let mut root = json!({"items":[{"id":"a","val":1}]});
        let err = delete_at_selector(&mut root, &segs("items[id=a]")).unwrap_err();
        assert_eq!(
            crate::exit::suggested_op_from_error(&err),
            Some("doc.delete_where"),
            "predicate on delete must expose suggested_op doc.delete_where (#2133): {err}"
        );
    }

    #[test]
    fn delete_intermediate_predicate_suggests_delete_where() {
        // Intermediate predicate (parent path of leaf key) must not fall through
        // to suggested_op doc.update (#2138).
        let mut root = json!({"items":[{"id":"a","val":1}]});
        let err = delete_at_selector(&mut root, &segs("items[id=a].val")).unwrap_err();
        let msg = err.to_string();
        assert_eq!(
            crate::exit::suggested_op_from_error(&err),
            Some("doc.delete_where"),
            "intermediate predicate on delete must suggest doc.delete_where (#2138): {err}"
        );
        assert!(
            msg.contains("delete-where") || msg.contains("delete_where") || msg.contains("items.0"),
            "English must point at delete-where / concrete path, not doc update: {msg}"
        );
        assert!(
            !msg.contains("doc update"),
            "must not suggest update-style English for delete intermediate: {msg}"
        );
    }

    #[test]
    fn set_intermediate_predicate_suggests_update() {
        let mut root = json!({"items":[{"id":"a","val":1}]});
        let err = set_at_path(&mut root, &segs("items[id=a].val"), json!(9)).unwrap_err();
        assert_eq!(
            crate::exit::suggested_op_from_error(&err),
            Some("doc.update"),
            "intermediate predicate on set still suggests doc.update (#2138): {err}"
        );
        assert!(
            err.to_string().contains("doc update"),
            "set intermediate English still points at doc update: {err}"
        );
    }

    #[test]
    fn move_predicate_has_no_suggested_op() {
        let mut root = json!({"items":[{"id":"a","val":1}]});
        // from path ends with predicate: no multi-match move sibling.
        let err = move_at_path(&mut root, &segs("items[id=a]"), &segs("elsewhere")).unwrap_err();
        assert!(
            crate::exit::suggested_op_from_error(&err).is_none(),
            "doc.move multi-match has no alternate op: {err}"
        );
        assert!(
            err.to_string().contains("wildcard/predicate"),
            "still fail-closed with predicate message: {err}"
        );
    }

    #[test]
    fn move_intermediate_predicate_has_no_suggested_op() {
        // Intermediate parent path under move must not invent doc.update (#2138).
        let mut root = json!({"items":[{"id":"a","val":1}], "elsewhere": 0});
        let err =
            move_at_path(&mut root, &segs("items[id=a].val"), &segs("elsewhere")).unwrap_err();
        assert!(
            crate::exit::suggested_op_from_error(&err).is_none(),
            "intermediate move predicate must omit suggested_op (#2138): {err}"
        );
        assert!(
            err.to_string().contains("wildcard/predicate"),
            "still fail-closed: {err}"
        );
        assert!(
            !err.to_string().contains("doc update"),
            "must not use update English for move intermediate: {err}"
        );
    }

    #[test]
    fn set_at_path_array_root_key_hints_document_index() {
        // Multi-doc YAML / top-level array: key at root needs 0.key / [0].key.
        let mut root = json!([{"a": 1}, {"b": 2}]);
        let err = set_at_path(&mut root, &segs("a"), json!(9)).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("array")
                && (msg.contains("0.a") || msg.contains("[0].a"))
                && msg.contains("index"),
            "got: {msg}"
        );
        assert!(
            !msg.eq("parent is not an object"),
            "bare message is not agent-actionable: {msg}"
        );
    }

    #[test]
    fn navigate_mut_array_root_bare_key_hints_index() {
        // append/prepend/navigate share this path (fixrealloop multi-doc).
        let mut root = json!([{"tags": ["a"]}, {"tags": ["b"]}]);
        let err = navigate_mut(&mut root, &segs("tags"), false, "doc.set").unwrap_err();
        let msg = err.to_string();
        assert!(
            crate::exit::is_type_error(&err),
            "expected type_error, got: {err}"
        );
        assert!(
            msg.contains("0.tags") || msg.contains("[0].tags"),
            "expected multi-doc index hint, got: {msg}"
        );
    }

    #[test]
    fn delete_at_selector_array_root_bare_key_is_type_error() {
        let mut root = json!([{"tags": ["a"]}, {"tags": ["b"]}]);
        let original = root.clone();
        let err = delete_at_selector(&mut root, &segs("tags")).unwrap_err();
        assert!(
            crate::exit::is_type_error(&err),
            "expected type_error not soft false, got: {err}"
        );
        let msg = err.to_string();
        assert!(
            msg.contains("0.tags") || msg.contains("[0].tags"),
            "expected multi-doc index hint, got: {msg}"
        );
        assert_eq!(root, original);
    }

    #[test]
    fn delete_at_selector_array_root_nested_key_is_type_error() {
        // Nested bare path (metadata.name) must not soft-succeed as "already gone".
        let mut root = json!([{"metadata": {"name": "a"}}, {"metadata": {"name": "b"}}]);
        let original = root.clone();
        let err = delete_at_selector(&mut root, &segs("metadata.name")).unwrap_err();
        assert!(
            crate::exit::is_type_error(&err),
            "expected type_error not soft false, got: {err}"
        );
        assert_eq!(root, original, "must not mutate on type error");
    }

    #[test]
    fn set_at_path_creates_key() {
        let mut root = json!({"x": {}});
        set_at_path(&mut root, &segs("x.y"), json!("hello")).unwrap();
        assert_eq!(root["x"]["y"], json!("hello"));
    }

    #[test]
    fn set_at_path_empty_selector_replaces_root() {
        // `.` / `` / `/` parse to no segments. Same meaning as `doc keys FILE .`.
        let mut root = json!({"a": 1});
        set_at_path(&mut root, &[], json!({"b": 2})).unwrap();
        assert_eq!(root, json!({"b": 2}));
        set_at_path(&mut root, &segs("."), json!({"c": 3})).unwrap();
        assert_eq!(root, json!({"c": 3}));
    }

    #[test]
    fn set_at_path_index_replaces_element() {
        let mut root = json!({"arr": [1, 2, 3]});
        set_at_path(&mut root, &segs("arr[1]"), json!(99)).unwrap();
        assert_eq!(root["arr"][1], json!(99));
    }

    #[test]
    fn delete_at_selector_removes_key() {
        let mut root = json!({"a": 1, "b": 2});
        let removed = delete_at_selector(&mut root, &segs("b")).unwrap();
        assert!(removed);
        assert_eq!(root, json!({"a": 1}));
    }

    #[test]
    fn delete_at_selector_missing_returns_false() {
        let mut root = json!({"a": 1});
        let removed = delete_at_selector(&mut root, &segs("z")).unwrap();
        assert!(!removed);
        assert_eq!(root, json!({"a": 1}), "missing delete must not mutate");
    }

    #[test]
    fn delete_at_selector_empty_segments() {
        let mut root = json!({"a": 1});
        let removed = delete_at_selector(&mut root, &[]).unwrap();
        assert!(!removed);
    }

    #[test]
    fn delete_where_removes_matching_items() {
        let mut root = json!({"items": [{"name": "a"}, {"name": "b"}, {"name": "a"}]});
        let count = delete_where(&mut root, &segs("items"), "name=a").unwrap();
        assert_eq!(count, 2);
        assert_eq!(root["items"], json!([{"name": "b"}]));
    }

    /// Table-driven delete_where / delete_at_selector / update_matching cases.
    #[test]
    fn delete_ops_table_driven_cases() {
        enum Op {
            DeleteWhere {
                selector: &'static str,
                pred: &'static str,
                expect_n: usize,
            },
            DeleteKey {
                selector: &'static str,
            },
            UpdateWildcard {
                selector: &'static str,
                value: serde_json::Value,
                expect_n: usize,
            },
        }
        let cases = [
            (
                "delete_where single match",
                json!({"items": [{"name": "a"}, {"name": "b"}, {"name": "c"}]}),
                Op::DeleteWhere {
                    selector: "items",
                    pred: "name=b",
                    expect_n: 1,
                },
                json!({"items": [{"name": "a"}, {"name": "c"}]}),
            ),
            (
                "delete_at_selector key",
                json!({"a": 1, "b": 2}),
                Op::DeleteKey { selector: "b" },
                json!({"a": 1}),
            ),
            (
                "update_matching wildcard values",
                json!({"items": [{"v": 1}, {"v": 2}]}),
                Op::UpdateWildcard {
                    selector: "items[*].v",
                    value: json!(99),
                    expect_n: 2,
                },
                json!({"items": [{"v": 99}, {"v": 99}]}),
            ),
        ];
        for (label, mut root, op, expected) in cases {
            match op {
                Op::DeleteWhere {
                    selector,
                    pred,
                    expect_n,
                } => {
                    let n = delete_where(&mut root, &segs(selector), pred).unwrap();
                    assert_eq!(n, expect_n, "{label}");
                }
                Op::DeleteKey { selector } => {
                    assert!(
                        delete_at_selector(&mut root, &segs(selector)).unwrap(),
                        "{label}"
                    );
                }
                Op::UpdateWildcard {
                    selector,
                    value,
                    expect_n,
                } => {
                    let n = update_matching(&mut root, &segs(selector), &value).unwrap();
                    assert_eq!(n, expect_n, "{label}");
                }
            }
            assert_eq!(root, expected, "case {label}");
        }
    }

    #[test]
    fn delete_where_invalid_predicate() {
        let mut root = json!({"items": []});
        let result = delete_where(&mut root, &segs("items"), "noequalssign");
        result.expect_err("expected error");
    }

    #[test]
    fn delete_where_simple_string_array() {
        // #1247: delete-where with _=value on simple arrays.
        let mut root = json!({"tags": ["alpha", "beta", "gamma", "beta"]});
        let count = delete_where(&mut root, &segs("tags"), "_=beta").unwrap();
        assert_eq!(count, 2);
        assert_eq!(root["tags"], json!(["alpha", "gamma"]));
    }

    #[test]
    fn delete_where_simple_number_array() {
        let mut root = json!({"nums": [1, 2, 3, 2]});
        let count = delete_where(&mut root, &segs("nums"), "_=2").unwrap();
        assert_eq!(count, 2);
        assert_eq!(root["nums"], json!([1, 3]));
    }

    #[test]
    fn delete_where_dot_key_also_works() {
        // Alternative syntax: .=value
        let mut root = json!({"vals": ["a", "b", "c"]});
        let count = delete_where(&mut root, &segs("vals"), ".=b").unwrap();
        assert_eq!(count, 1);
        assert_eq!(root["vals"], json!(["a", "c"]));
    }

    #[test]
    fn delete_where_nested_predicate_path() {
        // #1246: dotted predicate key for delete_where.
        let mut root = json!({
            "users": [
                {"name": "Alice", "prefs": {"notify": "true"}},
                {"name": "Bob", "prefs": {"notify": "false"}}
            ]
        });
        let count = delete_where(&mut root, &segs("users"), "prefs.notify=false").unwrap();
        assert_eq!(count, 1);
        assert_eq!(root["users"].as_array().unwrap().len(), 1);
        assert_eq!(root["users"][0]["name"], json!("Alice"));
    }

    #[test]
    fn delete_where_empty_key_errors() {
        let mut root = json!({"items": []});
        let result = delete_where(&mut root, &segs("items"), "=val");
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        let err = result.unwrap_err().to_string();
        assert!(
            err.contains("empty"),
            "expected empty-key error, got: {err}"
        );
    }

    #[test]
    fn delete_where_double_equals_errors() {
        let mut root = json!({"items": []});
        let result = delete_where(&mut root, &segs("items"), "k==v");
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        let err_msg = result.unwrap_err().to_string();
        assert!(
            err_msg.contains("predicate uses '=='"),
            "error should mention '==' predicate misuse: {err_msg}"
        );
    }

    #[test]
    fn delete_where_ne_removes_non_matching() {
        let mut root = json!({"items": [{"k": "a"}, {"k": "b"}, {"k": "a"}]});
        let n = delete_where(&mut root, &segs("items"), "k!=a").unwrap();
        assert_eq!(n, 1);
        assert_eq!(root["items"], json!([{"k": "a"}, {"k": "a"}]));
    }

    #[test]
    fn delete_where_numeric_compares() {
        let base = json!({"items": [{"n": 5}, {"n": 10}, {"n": 15}]});

        let mut root = base.clone();
        let n = delete_where(&mut root, &segs("items"), "n>=10").unwrap();
        assert_eq!(n, 2, ">=10");
        assert_eq!(root["items"], json!([{"n": 5}]));

        let mut root = base.clone();
        let n = delete_where(&mut root, &segs("items"), "n<=5").unwrap();
        assert_eq!(n, 1, "<=5");
        assert_eq!(root["items"], json!([{"n": 10}, {"n": 15}]));

        let mut root = base.clone();
        let n = delete_where(&mut root, &segs("items"), "n>10").unwrap();
        assert_eq!(n, 1, ">10");
        assert_eq!(root["items"], json!([{"n": 5}, {"n": 10}]));

        let mut root = base;
        let n = delete_where(&mut root, &segs("items"), "n<10").unwrap();
        assert_eq!(n, 1, "<10");
        assert_eq!(root["items"], json!([{"n": 10}, {"n": 15}]));
    }

    #[test]
    fn delete_where_scalar_ne() {
        let mut root = json!({"tags": ["a", "b", "a"]});
        let n = delete_where(&mut root, &segs("tags"), "_!=a").unwrap();
        assert_eq!(n, 1);
        assert_eq!(root["tags"], json!(["a", "a"]));
    }

    #[test]
    fn delete_where_mixed_array_objects_and_scalars() {
        // Mixed array containing both objects and scalar values.
        // Using _=value should only remove matching scalars, leaving objects untouched.
        let mut root = json!({"items": [1, {"name": "x"}, 2, "hello", 2]});
        let count = delete_where(&mut root, &segs("items"), "_=2").unwrap();
        assert_eq!(count, 2);
        assert_eq!(root["items"], json!([1, {"name": "x"}, "hello"]));
    }

    #[test]
    fn delete_where_mixed_array_string_match() {
        // Mixed array: string match should not affect objects or numbers.
        let mut root = json!({"items": ["keep", {"v": "drop"}, "drop", 42, "drop"]});
        let count = delete_where(&mut root, &segs("items"), "_=drop").unwrap();
        assert_eq!(count, 2);
        assert_eq!(root["items"], json!(["keep", {"v": "drop"}, 42]));
    }

    #[test]
    fn move_at_path_moves_value() {
        let mut root = json!({"src": 42, "dst": {}});
        move_at_path(&mut root, &segs("src"), &segs("dst.moved")).unwrap();
        assert!(root.get("src").is_none());
        assert_eq!(root["dst"]["moved"], json!(42));
    }

    #[test]
    fn move_at_path_empty_to_selector_fails() {
        let mut root = json!({"src": 42});
        let result = move_at_path(&mut root, &segs("src"), &[]);
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("empty to selector"),
            "should report empty to selector"
        );
    }

    #[test]
    fn set_at_path_on_null_root() {
        // Regression: doc set on an empty YAML file (parsed as null)
        // should convert null to an empty object, not error.
        let mut root = serde_json::Value::Null;
        set_at_path(&mut root, &segs("name"), json!("my-app")).unwrap();
        assert_eq!(root, json!({"name": "my-app"}));
    }

    #[test]
    fn navigate_mut_create_from_null() {
        // Regression: navigate_mut with create=true should handle
        // null nodes by converting them to objects.
        let mut root = serde_json::Value::Null;
        let val = navigate_mut(&mut root, &segs("a.b"), true, "doc.set").unwrap();
        assert!(val.is_object());
        assert!(root.is_object());
    }

    #[test]
    fn deep_merge_overlays_objects() {
        let mut base = json!({"a": 1, "b": {"c": 2}});
        let other = json!({"b": {"d": 3}, "e": 4});
        deep_merge(&mut base, &other);
        assert_eq!(base["a"], json!(1));
        assert_eq!(base["b"]["c"], json!(2));
        assert_eq!(base["b"]["d"], json!(3));
        assert_eq!(base["e"], json!(4));
    }

    #[test]
    fn update_matching_wildcard() {
        let mut root = json!({"items": [{"v": 1}, {"v": 2}]});
        let count = update_matching(&mut root, &segs("items[*].v"), &json!(0)).unwrap();
        assert_eq!(count, 2);
        assert_eq!(root, json!({"items": [{"v": 0}, {"v": 0}]}));
    }

    // Regression: navigate_mut with create=true should produce a clear error
    // when an intermediate value is a non-object (e.g. string), not a generic
    // "expected object" that omits the actual type.
    #[test]
    fn navigate_mut_error_on_non_object_intermediate() {
        let mut root = json!({"a": "scalar"});
        let path = segs("a.b");
        let err = navigate_mut(&mut root, &path, true, "doc.set").unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("string"),
            "error should mention the actual type 'string', got: {msg}"
        );
        assert!(
            msg.contains("'b'"),
            "error should mention the failing key 'b', got: {msg}"
        );
    }

    /// #1196: Moving an element forward within the same array.
    #[test]
    fn move_at_path_intra_array_forward() {
        let mut root = json!({"arr": [10, 20, 30]});
        move_at_path(&mut root, &segs("arr[0]"), &segs("arr[2]")).unwrap();
        assert_eq!(root["arr"], json!([20, 30, 10]));
    }

    /// #1196: Moving an element backward within the same array.
    #[test]
    fn move_at_path_intra_array_backward() {
        let mut root = json!({"arr": [10, 20, 30]});
        move_at_path(&mut root, &segs("arr[2]"), &segs("arr[0]")).unwrap();
        assert_eq!(root["arr"], json!([30, 10, 20]));
    }

    /// #2472: `items.1` is Key("1"), not Index. Same-array move must still
    /// remove-then-insert for every dot/bracket pairing.
    fn assert_same_array_move_1_to_0(from: &str, to: &str) {
        let mut root = json!({"items": ["a", "b", "c"]});
        move_at_path(&mut root, &segs(from), &segs(to)).unwrap();
        assert_eq!(
            root["items"],
            json!(["b", "a", "c"]),
            "from={from} to={to} produced {root}"
        );
    }

    #[test]
    fn move_at_path_same_array_bracket_to_bracket() {
        assert_same_array_move_1_to_0("items[1]", "items[0]");
    }

    #[test]
    fn move_at_path_same_array_dot_to_dot() {
        assert_same_array_move_1_to_0("items.1", "items.0");
    }

    #[test]
    fn move_at_path_same_array_bracket_to_dot() {
        assert_same_array_move_1_to_0("items[1]", "items.0");
    }

    #[test]
    fn move_at_path_same_array_dot_to_bracket() {
        assert_same_array_move_1_to_0("items.1", "items[0]");
    }

    #[test]
    fn move_field_into_earlier_array_slot_keeps_the_sibling() {
        let mut root = json!([{"name": "a"}, {"name": "b"}]);
        move_at_path(&mut root, &segs("1.name"), &segs("[0]")).unwrap();
        assert_eq!(root, json!(["b", {"name": "a"}, {}]));
    }

    #[test]
    fn move_field_at_the_insert_index_follows_the_shift() {
        let mut root = json!([{"name": "a"}, {"name": "b"}]);
        move_at_path(&mut root, &segs("0.name"), &segs("[0]")).unwrap();
        assert_eq!(root, json!(["a", {}, {"name": "b"}]));
    }

    #[test]
    fn move_into_descendant_rejects_mixed_bracket_and_dot() {
        let original = json!({"items": [{"child": {"a": 1}}]});
        let mut root = original.clone();
        let err = move_at_path(
            &mut root,
            &segs("items[0].child"),
            &segs("items.0.child.nested"),
        )
        .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert!(err.to_string().contains("descendant"), "{err}");
        assert_eq!(root, original);

        let mut root = json!([{"a": 1}]);
        let err = move_at_path(&mut root, &segs("[0]"), &segs("0.nested.new")).unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert_eq!(root, json!([{"a": 1}]));

        let original = json!({"items": [{"child": {"a": 1}}]});
        let mut root = original.clone();
        let err = move_at_path(
            &mut root,
            &segs("items.0.child"),
            &segs("items.00.child.nested"),
        )
        .unwrap_err();
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert_eq!(root, original);
    }

    #[test]
    fn move_inside_array_accepts_padded_dot_index() {
        let mut root = json!({"rows": [["a", "b", "c"]]});
        move_at_path(&mut root, &segs("rows.0[0]"), &segs("rows.00[2]")).unwrap();
        assert_eq!(root, json!({"rows": [["b", "c", "a"]]}));
    }

    #[test]
    fn move_does_not_treat_padded_object_key_as_bracket_index() {
        let original = json!({"01": "b", "1": "a"});
        let mut root = original.clone();
        let err = move_at_path(&mut root, &segs("01"), &segs("[1]")).unwrap_err();
        assert_eq!(root, original, "{err}");
    }

    #[test]
    fn move_inside_array_accepts_mixed_parent_notation() {
        let mut root = json!({"rows": [["a", "b", "c"]]});
        move_at_path(&mut root, &segs("rows[0][0]"), &segs("rows.0[2]")).unwrap();
        assert_eq!(root, json!({"rows": [["b", "c", "a"]]}));

        let mut root = json!({"rows": [["a", "b"]]});
        move_at_path(&mut root, &segs("rows[0][0]"), &segs("rows.0[1]")).unwrap();
        assert_eq!(root, json!({"rows": [["b", "a"]]}));
    }

    #[test]
    fn move_equivalent_bracket_and_dot_path_is_noop() {
        let original = json!({"rows": [["a", "b"]]});
        let mut root = original.clone();
        move_at_path(&mut root, &segs("rows[0][0]"), &segs("rows.0[0]")).unwrap();
        assert_eq!(root, original);
    }

    #[test]
    fn move_field_into_nested_array_accepts_mixed_index_notation() {
        let mut root = json!([[{"name": "a"}, {"name": "b"}]]);
        move_at_path(&mut root, &segs("0[1].name"), &segs("[0][0]")).unwrap();
        assert_eq!(root, json!([["b", {"name": "a"}, {}]]));
    }

    #[test]
    fn move_at_path_numeric_object_key_is_not_array_index() {
        let mut root = json!({"map": {"1": "a", "0": "b", "x": "c"}});
        move_at_path(&mut root, &segs("map.1"), &segs("map.2")).unwrap();
        assert_eq!(root["map"], json!({"0": "b", "2": "a", "x": "c"}));
    }

    // ── #1288: numeric dot-notation on arrays ──────────────────────

    #[test]
    fn navigate_mut_numeric_dot_notation_on_array() {
        let mut root = json!({"env": [{"value": "A"}, {"value": "B"}]});
        let val = navigate_mut(&mut root, &segs("env.0.value"), false, "doc.set").unwrap();
        assert_eq!(val, &json!("A"));
    }

    #[test]
    fn set_at_path_numeric_dot_notation() {
        let mut root = json!({"items": [10, 20, 30]});
        set_at_path(&mut root, &segs("items.1"), json!(99)).unwrap();
        assert_eq!(root["items"][1], json!(99));
    }

    #[test]
    fn set_at_path_numeric_dot_notation_out_of_bounds() {
        let mut root = json!({"items": [10, 20]});
        let result = set_at_path(&mut root, &segs("items.99"), json!(0));
        assert!(result.is_err(), "expected error, got Ok: {result:?}");
        assert!(
            result.unwrap_err().to_string().contains("out of bounds"),
            "should report out of bounds"
        );
    }

    #[test]
    fn delete_at_selector_numeric_dot_notation() {
        let mut root = json!({"arr": ["a", "b", "c"]});
        let removed = delete_at_selector(&mut root, &segs("arr.1")).unwrap();
        assert!(removed);
        assert_eq!(root["arr"], json!(["a", "c"]));
    }

    #[test]
    fn update_matching_numeric_dot_notation() {
        let mut root = json!({"env": [{"name": "A"}, {"name": "B"}]});
        let count = update_matching(&mut root, &segs("env.0.name"), &json!("X")).unwrap();
        assert_eq!(count, 1);
        assert_eq!(root["env"][0]["name"], json!("X"));
    }

    #[test]
    fn move_at_path_numeric_dot_notation() {
        let mut root = json!({"src": ["a", "b"], "dst": {}});
        move_at_path(&mut root, &segs("src.0"), &segs("dst.moved")).unwrap();
        assert_eq!(root["dst"]["moved"], json!("a"));
        assert_eq!(root["src"], json!(["b"]));
    }

    /// #1196: Moving a key to itself must be a no-op, not a deletion.
    #[test]
    fn move_at_path_same_key_is_noop() {
        let mut root = json!({"a": 1, "b": 2});
        move_at_path(&mut root, &segs("a"), &segs("a")).unwrap();
        assert_eq!(root, json!({"a": 1, "b": 2}));
    }

    /// #1196: Moving an array element to its own index is a no-op.
    #[test]
    fn move_at_path_same_index_is_noop() {
        let mut root = json!({"arr": [10, 20, 30]});
        move_at_path(&mut root, &segs("arr[1]"), &segs("arr[1]")).unwrap();
        assert_eq!(root["arr"], json!([10, 20, 30]));
    }

    /// #1183: When destination insertion fails, the source value must be
    /// preserved in the tree (not silently dropped).
    #[test]
    fn move_at_path_preserves_source_on_dest_failure() {
        let mut root = json!({"src": 42, "blocker": "string"});
        let from = segs("src");
        let to = segs("blocker.nested");
        // Destination parent "blocker" is a string, not an object.
        let result = move_at_path(&mut root, &from, &to);
        result.expect_err("expected error");
        // Source must still be present after the failed move.
        assert_eq!(
            root.get("src"),
            Some(&json!(42)),
            "source value must be preserved on destination failure: {root}"
        );
    }

    #[test]
    fn reject_blank_merge_overlay_empty_object_is_ok() {
        reject_blank_merge_overlay(&json!({})).expect("{} is a no-op object merge");
    }

    #[test]
    fn reject_blank_merge_overlay_empty_array_is_invalid() {
        let err = reject_blank_merge_overlay(&json!([])).expect_err("[] wipes");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert!(err.to_string().contains("empty array"), "{err}");
    }

    #[test]
    fn reject_blank_merge_overlay_nested_blank_key() {
        let err = reject_blank_merge_overlay(&json!({"a": {"": 1}})).expect_err("nested blank");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
        assert!(err.to_string().contains("object key"), "{err}");
    }

    #[test]
    fn reject_blank_merge_overlay_blank_key_in_array_element() {
        let err = reject_blank_merge_overlay(&json!([{"   ": 1}])).expect_err("array blank key");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
    }

    #[test]
    fn reject_blank_merge_overlay_top_level_blank_key() {
        let err = reject_blank_merge_overlay(&json!({"": 1})).expect_err("top-level blank");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
    }

    #[test]
    fn reject_blank_merge_overlay_nested_empty_string_value_is_ok() {
        reject_blank_merge_overlay(&json!({"a": ""})).expect("clear-field overlay");
        reject_blank_merge_overlay(&json!({"a": "  "})).expect("nested whitespace value");
        reject_blank_merge_overlay(&json!({"a": "ok"})).expect("nested string");
    }

    #[test]
    fn reject_blank_merge_overlay_top_level_blank_string_is_invalid() {
        let err = reject_blank_merge_overlay(&json!("   ")).expect_err("top-level wipe");
        assert!(crate::exit::is_invalid_input(&err), "{err}");
    }
}
