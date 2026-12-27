//! Runs the generator: every file of the project from the wiring and the graph.

use crate::generate::{Params, load, params, read_file, wiring_hpp};
use crate::model::Language;
use crate::{emit, emit_c, emit_entry, emit_model};
use kiln_abi::header::{self, Info};
use kiln_abi::irv1;
use kiln_abi::plugin::{Gen, GenResult};
use std::collections::BTreeMap;

/// Returns every file of the project: the wiring table, and, when the parameter
/// contract= is given, the application base, the codec header and both entries.
pub fn render_all(
    map: &BTreeMap<String, String>,
    file: Option<&irv1::File>,
) -> Result<Vec<(String, String)>, String> {
    let p: Params = params(map).map_err(|e| e.to_string())?;
    let w = load(&p)?;
    let info = Info {
        plugin_version: crate::VERSION.into(),
        source: w.proto.clone(),
        ..Info::default()
    };
    let head = header::render("//", &info);
    let stem = format!("gen/firmware/{}", w.name);
    let mut files = vec![(
        format!("{stem}.wiring.hpp"),
        wiring_hpp(&w, &head).map_err(|e| e.to_string())?,
    )];
    if let Some(plan) = crate::find_plan::plan(&w, &p.wiring)? {
        files.extend(crate::find_out::files(&plan, &stem, &head));
    }
    if let (Some(c), Some(f)) = (&p.contract, file) {
        let contract = read_file("contract", c).map_err(|e| e.to_string())?;
        let proj = emit_model::project(f, &contract, &w)?;
        files.push((format!("{stem}.codec.hpp"), emit::codec(&proj, &head)));
        let mut app = emit::app(&proj, &head);
        if let Some(c) = &w.claim {
            app = crate::claim::add(app, &proj.service, &emit_model::ident(&c.value))?;
        }
        files.push((format!("{stem}.app.hpp"), app));
        files.push((
            format!("{stem}.main.cpp"),
            emit_entry::main_cpp(&proj, &head),
        ));
        files.push((
            format!("{stem}.app_main.cpp"),
            emit_entry::app_main_cpp(&proj, &head),
        ));
        if w.language == Language::C {
            files.push((format!("{stem}.app.h"), emit_c::app_h(&proj, &head)?));
            files.push(("gen/firmware/app.hpp".into(), emit_c::app_hpp(&proj, &head)));
        }
    }
    Ok(files)
}

/// Writes the files of the project.
pub fn generate(g: &Gen) -> GenResult {
    let p = params(&g.params()).map_err(|e| e.to_string())?;
    let mut graph = None;
    if p.contract.is_some() {
        for f in g.files_to_generate() {
            if let Some(f) = g.ir_file(f.name())?
                && !f.services.is_empty()
            {
                graph = Some(f);
            }
        }
    }
    for (name, text) in render_all(&g.params(), graph)? {
        g.write(name, text);
    }
    Ok(())
}
