//! `LARP_MESH_EXACT`: mesh programs tell the host their own vertex and
//! primitive counts instead of the declared maxima. Ported from GIMZZY's
//! larp fork v3.0.0 (GPL-3.0-or-later; its `meshexact.rs` and
//! `meshcounts.rs`, design RESEARCH-MESH-EXPORT-6DEC section 6), the live
//! form only: its report buffer and verify lowering are left out.
//!
//! The console program sends its counts from one lane in one allocation
//! request (`s_sendmsg` 9, `m0 = vertices | primitives << 12`), inside a
//! branch only that lane takes; DXIL wants one `setMeshOutputCounts` that
//! dominates every output write, with the same values in every thread.
//! Without this switch the host gets the declared maxima and every
//! primitive past the program's own count is culled one by one
//! (`Lower::mesh_prologue`): the host still makes room for and walks every
//! declared slot. With it, [`plan`] finds the two count values in the
//! block before that branch, which every lane runs ("block D", the request
//! block's immediate dominator), and the call goes at its exit with the
//! counts clamped to the maxima; a lane at or past a count writes nothing
//! there, and a primitive naming a vertex at or past the vertex count is
//! culled.
//!
//! Modes (unset, `0`, `off`: today's translation, the maxima):
//! - `report`: translation unchanged; each mesh program lowered is counted
//!   by whether it has a plan or why not ([`summary`]).
//! - `1`: the program's own counts where a plan holds; a program without
//!   one keeps the maxima.
//!
//! The switch is part of the shader cache's key (`crate::SWITCHES`):
//! turning it on or off translates every shader again once.
//!
//! What can go wrong, and what guards it: the call must come once, before
//! any output write, in every thread (DXIL; a missing or misplaced one
//! fails the validator, `larp translate --validate`); D must not be in a
//! loop, behind which an export lies only through D, and reached by every
//! lane ([`plan`]; `Lower::mesh_exact_live` drops a plan whose D a stripped
//! form leaves out or not every lane runs); the counts must be one value
//! for the whole group (they are scalars, one per console wave: a program
//! whose waves computed different counts would hand the host different
//! values, which no check here catches; GIMZZY's verify form only compared
//! the lanes of one host wave).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;

use crate::gfx10::{Fields, Operand};
use crate::ir::{Exit, M0, Program, Reg, Value};

/// The mode of [`mesh_exact`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshExact {
    Off,
    Report,
    Live,
}

impl MeshExact {
    /// The switch's value for this mode.
    pub fn name(self) -> &'static str {
        match self {
            MeshExact::Off => "0",
            MeshExact::Report => "report",
            MeshExact::Live => "1",
        }
    }
}

/// The mode of a switch value (`None`: unset); the second is the value when
/// it is none of the known ones (then off).
fn parse(v: Option<&str>) -> (MeshExact, Option<String>) {
    let Some(v) = v else {
        return (MeshExact::Off, None);
    };
    let v = v.trim().to_ascii_lowercase();
    match v.as_str() {
        "" | "0" | "off" => (MeshExact::Off, None),
        "report" => (MeshExact::Report, None),
        "1" | "on" => (MeshExact::Live, None),
        _ => (MeshExact::Off, Some(v)),
    }
}

/// The switch as set (read once), and the value it was set to when that is
/// none of the known ones (then off).
pub fn mesh_exact_setting() -> (MeshExact, Option<&'static str>) {
    static SET: std::sync::OnceLock<(MeshExact, Option<&'static str>)> = std::sync::OnceLock::new();
    *SET.get_or_init(|| {
        let v = std::env::var_os("LARP_MESH_EXACT");
        let (mode, unknown) = parse(v.as_ref().map(|v| v.to_string_lossy()).as_deref());
        (mode, unknown.map(|u| &*Box::leak(u.into_boxed_str())))
    })
}

/// The mode translations run in (`LARP_MESH_EXACT`).
pub fn mesh_exact() -> MeshExact {
    mesh_exact_setting().0
}

/// Where the counts are and where the call goes.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plan {
    /// IR block D: the request block's immediate dominator; the call goes at its exit.
    pub block: usize,
    pub vertices: Value,
    pub primitives: Value,
}

const SHAPE: &str = "m0 shape";

/// The count plan of mesh program `p` whose exports lie in `export_blocks`,
/// or why there is none.
pub(super) fn plan(p: &Program, export_blocks: &HashSet<usize>, alloc_req: u16) -> Result<Plan, &'static str> {
    let requests: Vec<(usize, usize)> = p
        .blocks
        .iter()
        .enumerate()
        .flat_map(|(b, blk)| blk.insts.iter().enumerate().map(move |(i, inst)| (b, i, inst)))
        .filter(|(_, _, inst)| {
            inst.name() == "s_sendmsg" && matches!(inst.fields, Fields::Sopp { imm } if imm & 0xF == alloc_req)
        })
        .map(|(b, i, _)| (b, i))
        .collect();
    let &[(a, ri)] = &requests[..] else {
        return Err("requests");
    };
    let mut def: HashMap<Value, (usize, usize)> = HashMap::new();
    for (b, blk) in p.blocks.iter().enumerate() {
        for (i, inst) in blk.insts.iter().enumerate() {
            for &(_, w) in &inst.writes {
                def.insert(w, (b, i));
            }
        }
    }
    let inst_at = |(b, i): (usize, usize)| &p.blocks[b].insts[i];
    let scalar_src = |inst: &crate::ir::Inst, k: usize| -> Option<Value> {
        let Fields::Sop { src, .. } = &inst.fields else { return None };
        match src.get(k)? {
            &Operand::Scalar { code, dwords: 1 } => inst.read(Reg::S(code)),
            _ => None,
        }
    };
    // a value through its plain copies
    let moves = |mut v: Value| -> Value {
        for _ in 0..64 {
            match def.get(&v).map(|&s| inst_at(s)) {
                Some(inst) if inst.name() == "s_mov_b32" => match scalar_src(inst, 0) {
                    Some(w) => v = w,
                    None => break,
                },
                _ => break,
            }
        }
        v
    };
    let m0 = inst_at((a, ri)).read(Reg::S(M0)).ok_or(SHAPE)?;
    let or = def.get(&moves(m0)).map(|&s| inst_at(s)).ok_or(SHAPE)?;
    if or.name() != "s_or_b32" {
        return Err(SHAPE);
    }
    let sides = [scalar_src(or, 0).ok_or(SHAPE)?, scalar_src(or, 1).ok_or(SHAPE)?].map(moves);
    // `s_lshl_b32 x, 12` (inline constant 12 is code 140): the primitive count's side
    let shifted = |v: Value| -> Option<Value> {
        let inst = def.get(&v).map(|&s| inst_at(s))?;
        let Fields::Sop { src, .. } = &inst.fields else { return None };
        let by_12 = matches!(src.get(1), Some(Operand::Const(140)) | Some(Operand::Literal(12)));
        (inst.name() == "s_lshl_b32" && by_12).then(|| scalar_src(inst, 0)).flatten().map(moves)
    };
    let (vertices, primitives) = match (shifted(sides[0]), shifted(sides[1])) {
        (None, Some(pr)) => (sides[0], pr),
        (Some(pr), None) => (sides[1], pr),
        _ => return Err(SHAPE),
    };
    // V and P: made outside the request block (not by its instructions, not by its joins)
    let phis_a: HashSet<Value> = p.blocks[a].phis.iter().map(|phi| phi.value).collect();
    for v in [vertices, primitives] {
        if def.get(&v).is_some_and(|d| d.0 == a) || phis_a.contains(&v) {
            return Err(SHAPE);
        }
    }
    let order = crate::ir::reverse_postorder(&p.blocks);
    let mut index = vec![usize::MAX; p.blocks.len()];
    for (n, &b) in order.iter().enumerate() {
        index[b] = n;
    }
    let idom = crate::ir::idoms(&p.blocks, &order, &index);
    let d = idom[a];
    if d == usize::MAX || d == a {
        return Err("request in the entry");
    }
    // every block reached from the entry without passing D
    let without_d = reached(p, 0, d);
    if export_blocks.contains(&d) || export_blocks.iter().any(|&e| without_d[e]) {
        return Err("export not behind");
    }
    let ends = |b: usize| matches!(p.blocks[b].exit, Exit::End | Exit::Indirect);
    if d != 0 && (0..p.blocks.len()).any(|b| without_d[b] && ends(b)) {
        return Err("not every lane");
    }
    // D again from its own successors: a loop
    let mut again = vec![false; p.blocks.len()];
    let mut stack: Vec<usize> = p.blocks[d].exit.successors().to_vec();
    while let Some(b) = stack.pop() {
        if b == d {
            return Err("in a loop");
        }
        if !std::mem::replace(&mut again[b], true) {
            stack.extend(p.blocks[b].exit.successors());
        }
    }
    Ok(Plan { block: d, vertices, primitives })
}

/// The blocks reached from `from` without entering `avoid` (`from` itself
/// counts unless it is `avoid`).
fn reached(p: &Program, from: usize, avoid: usize) -> Vec<bool> {
    let mut seen = vec![false; p.blocks.len()];
    if from == avoid {
        return seen;
    }
    let mut stack = vec![from];
    seen[from] = true;
    while let Some(b) = stack.pop() {
        for s in p.blocks[b].exit.successors() {
            if s != avoid && !seen[s] {
                seen[s] = true;
                stack.push(s);
            }
        }
    }
    seen
}

/// Mesh programs lowered, by class: `exact` or the reason the plan failed.
static CLASSES: Mutex<BTreeMap<&'static str, u64>> = Mutex::new(BTreeMap::new());

/// Counts one lowered mesh program in `class`.
pub(super) fn tally(class: &'static str) {
    *CLASSES.lock().unwrap_or_else(|e| e.into_inner()).entry(class).or_insert(0) += 1;
}

/// The translation-time tally as one line (`None` with the switch off):
/// mesh programs lowered this run (a translation served from the shader
/// cache is not lowered and not counted) by class.
pub fn summary() -> Option<String> {
    let mode = mesh_exact();
    if mode == MeshExact::Off {
        return None;
    }
    let classes = CLASSES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let total: u64 = classes.values().sum();
    let exact = classes.get("exact").copied().unwrap_or(0);
    let pct = if total == 0 { 0.0 } else { 100.0 * exact as f64 / total as f64 };
    let fallback: Vec<String> =
        classes.iter().filter(|(k, _)| **k != "exact").map(|(k, n)| format!("{k}={n}")).collect();
    Some(format!(
        "mesh exact (LARP_MESH_EXACT={}): mesh programs lowered this run {total}: with a plan {exact} ({pct:.1} %){}, \
         the maxima {} [{}]",
        mode.name(),
        if mode == MeshExact::Live { ", their own counts" } else { ", counted only" },
        total - exact,
        fallback.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::{MeshExact, parse};

    #[test]
    fn the_switch_parses_or_stays_off() {
        assert_eq!(parse(None).0, MeshExact::Off);
        assert_eq!(parse(Some("0")).0, MeshExact::Off);
        assert_eq!(parse(Some(" Report ")).0, MeshExact::Report);
        assert_eq!(parse(Some("1")).0, MeshExact::Live);
        assert_eq!(parse(Some("on")).0, MeshExact::Live);
        let (mode, unknown) = parse(Some("yes"));
        assert_eq!(mode, MeshExact::Off);
        assert_eq!(unknown.as_deref(), Some("yes"));
    }
}
