//! Runs the generator: every file of the project from the wiring and the graph.

use crate::generate::{Params, load, params, read_file, wiring_hpp};
use crate::model::{Language, Wiring};
use crate::{emit, emit_c, emit_device, emit_entry, emit_model, encryption, framework, pin_table};
use kiln_abi::header::{self, Info};
use kiln_abi::irv1;
use kiln_abi::plugin::{Gen, GenResult};
use std::collections::BTreeMap;

/// What the header names as the source: the proto, or firmware.yaml when the project has no proto.
fn source(w: &Wiring) -> String {
    if w.proto.is_empty() {
        "firmware.yaml".into()
    } else {
        w.proto.clone()
    }
}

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
        source: source(&w),
        ..Info::default()
    };
    let head = header::render("//", &info);
    let hash_head = header::render("#", &info);
    let stem = format!("gen/firmware/{}", w.name);
    let mut files = vec![(
        format!("{stem}.wiring.hpp"),
        wiring_hpp(&w, &head).map_err(|e| e.to_string())?,
    )];
    if let Some(plan) = crate::find_plan::plan(&w, &p.wiring)? {
        files.extend(crate::find_out::files(&plan, &stem, &head));
    }
    if let (Some(c), Some(f)) = (&p.contract, file) {
        framework::package(&w.build.framework.value, &f.node.name, &f.package)?;
        let contract = read_file("contract", c).map_err(|e| e.to_string())?;
        let mut proj = if w.proto.is_empty() {
            emit_model::bare(&contract, &w)?
        } else {
            emit_model::project(f, &contract, &w)?
        };
        if w.proto.is_empty() && w.language == Language::C {
            return Err("language: c needs a proto file with your own service (proto:); a device with only the standard service has no code to write.".into());
        }
        let mut app = if w.proto.is_empty() {
            emit_device::bare_app(&proj, &head)
        } else {
            files.push((format!("{stem}.codec.hpp"), emit::codec(&proj, &head)));
            files.push((
                format!("gen/host/{}.ctl.cpp", w.name),
                crate::emit_ctl::ctl_cpp(&proj, f, &head)?,
            ));
            emit::app(&proj, &head)
        };
        if w.gateway.value {
            use crate::emit_gateway::{handlers, table};
            let service = &f.services[0]; // emit_model::project has checked that there is one
            files.push((
                "gen/gateway/src/table.rs".into(),
                table(service, &contract, &head)?,
            ));
            files.push((
                "gen/gateway/src/handlers.rs".into(),
                handlers(service, &head),
            ));
        }
        if let Some(c) = &w.claim {
            app = crate::claim::add(app, &proj, &emit_model::ident(&c.value))?;
        }
        let rows = crate::settings::rows(&w, f)?;
        if w.device_service && (w.claim.is_some() || !rows.is_empty()) {
            app = crate::emit_settings::add(app, &proj, &rows, w.claim.is_some())?;
            proj.settings = Some(crate::emit_c_settings::Decl {
                rows: rows.clone(),
                claim: w.claim.is_some(),
            });
        }
        if !w.proto.is_empty() {
            proj.remembered = crate::remembered::values(f)?;
        }
        if !proj.remembered.is_empty() {
            app = crate::emit_remembered::add(app, &proj, &proj.remembered, w.claim.is_some())?;
            files.push((
                format!("{stem}.remembered.hpp"),
                crate::emit_remembered::remembered_hpp(&proj, &proj.remembered, &head),
            ));
        }
        if !w.device_service && crate::settings_service::message(f).is_some() {
            app = crate::settings_service::note(app, &w.proto)?;
        }
        if !rows.is_empty() {
            files.push((
                format!("{stem}.settings.hpp"),
                crate::emit_settings::settings_hpp(&w.name, &rows, &head),
            ));
        }
        if let Some(key) = &w.encryption {
            app = encryption::add(app, key.value)?;
            files.push((encryption::MARKER.into(), encryption::marker(&hash_head)));
        } else if w.config.is_some() {
            app = encryption::add_switch(app)?;
            files.push((
                encryption::MARKER.into(),
                encryption::marker_switch(&hash_head),
            ));
        }
        files.push((format!("{stem}.app.hpp"), app));
        let mut main = emit_entry::main_cpp(&proj, &head);
        let mut board = match w.build.framework.value.as_str() {
            framework::ESP_IDF => {
                let text = if w.config.is_some() {
                    crate::emit_switch::app_main_cpp(&proj, &head)
                } else {
                    emit_entry::app_main_cpp(&proj, &head)
                };
                let secure = w.encryption.is_some();
                Some((
                    "app_main.cpp",
                    if secure {
                        encryption::entry(&text)
                    } else {
                        text
                    },
                ))
            }
            framework::ARDUINO => Some(("ino", crate::emit_sketch::sketch(&proj, &head))),
            _ => None,
        };
        if w.device_service {
            let table = pin_table::load(p.runtime.as_deref(), &w.build.board.value)?;
            files.push((
                format!("{stem}.device.hpp"),
                emit_device::device_hpp(&w, &table, &head),
            ));
            main = emit_device::entry(&main);
            board = board.map(|(file, text)| (file, emit_device::entry(&text)));
        }
        files.push((format!("{stem}.main.cpp"), main));
        files.extend(board.map(|(file, text)| (format!("{stem}.{file}"), text)));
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
