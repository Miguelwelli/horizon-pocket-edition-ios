//! The code mods this app was built with: mg_vr_box 0.1.0, mg_aranha 0.1.0. Written by tools/ios_native_sdk.py for this
//! build; the file in the repository is the one of an app without mods.

/// The mods compiled into this program, as the engine checks their packages against them.
static BUILT: &[mod_platform::__private::native::BuiltMod] = &[
    mod_platform::__private::native::BuiltMod {
        id: "mg_vr_box",
        version: "0.1.0",
        side: mod_platform::Side::Client,
    },
    mod_platform::__private::native::BuiltMod {
        id: "mg_aranha",
        version: "0.1.0",
        side: mod_platform::Side::Both,
    },
];

/// The mods' entries and typed listeners in the order they were built in, and their packages (beside
/// the program, in `horizon-native-mods/`), for `horizon_mod_host::load_code`. A package that does not
/// read leaves every mod out, with the reason in the log: the engine refuses an entry without its
/// checked manifest.
pub fn built() -> (
    Vec<mod_platform::ModEntry>,
    Vec<horizon_mod_host::SlotListener>,
    horizon_mod_package::runtime::Runtime,
) {
    let packages = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|program| {
            horizon_mod_package::runtime::Runtime::load(&program, BUILT)
                .map_err(|error| error.to_string())
        });
    match packages {
        Ok(packages) => {
            // In stderr.log, before the game's own log opens (the Simulator's check reads it).
            eprintln!("Horizon: mods built into this app: mg_vr_box 0.1.0, mg_aranha 0.1.0");
            (
                vec![
        hmod_mg_vr_box::horizon_pe_entry::entry(),
        hmod_mg_aranha::horizon_pe_entry::entry(),
                ],
                Vec::new(),
                packages,
            )
        }
        Err(error) => {
            eprintln!("Horizon: the mods this app was built with are left out: {error}");
            Default::default()
        }
    }
}
