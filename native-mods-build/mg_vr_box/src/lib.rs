//! MG VR Box 0.1.0 — mod cliente nativo para o Horizon 26.3.
//!
//! O que ele faz: desenha uma mira em cada metade da tela (a 1/4 e a 3/4 da
//! largura) e uma divisoria preta no meio, cobrindo a mira original do centro.
//! Assim, com o shader pack que duplica a imagem do mundo, cada olho ve a
//! sua mira no centro da sua metade.
//!
//! O que ele NAO faz: duplicar a imagem do mundo. A API de mods nao entrega a
//! cor da cena para um mod (o pipeline de render de mod so le profundidade e
//! textura de sprite), entao quem duplica a tela e o shader pack
//! (`mg-vr-box-duplica-tela-*.zip` no iPhone, `.hshader` no desktop).
//! HUD, menus e botoes de toque tambem nao duplicam.

use mod_api::{ClientHost, GuiLayerPostEvent, Hooks};

#[derive(Default)]
struct Mod;

/// Desenha uma mira simples (cruz) centrada em (`cx`, `cy`), em pixels de GUI.
fn crosshair(draw: &mod_api::DrawContext, cx: f32, cy: f32) {
    // Sombra escura atras, para a mira aparecer em qualquer fundo.
    draw.fill([cx - 8.0, cy - 2.0, 16.0, 4.0], 0xAA00_0000);
    draw.fill([cx - 2.0, cy - 8.0, 4.0, 16.0], 0xAA00_0000);
    // Cruz branca por cima.
    draw.fill([cx - 7.0, cy - 1.0, 14.0, 2.0], 0xFFFF_FFFF);
    draw.fill([cx - 1.0, cy - 7.0, 2.0, 14.0], 0xFFFF_FFFF);
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Roda logo depois da camada da mira do jogo, so quando ela aparece.
    fn gui_layer_post(&self, _host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer != "minecraft:crosshair" {
            return;
        }
        let [w, h] = event.draw.size();
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        // Divisoria preta no meio: separa os dois olhos e cobre a mira
        // original, que fica bem no centro da tela.
        event.draw.fill([w / 2.0 - 8.0, 0.0, 16.0, h], 0xFF00_0000);
        // Uma mira no centro de cada metade.
        crosshair(&event.draw, w / 4.0, h / 2.0);
        crosshair(&event.draw, w * 3.0 / 4.0, h / 2.0);
    }
}

/// Horizon PE: this mod's entry for the app's program, which it is compiled into
/// (tools/ios_native_sdk.py; crates/horizon-ios-game/src/built_mods.rs).
#[doc(hidden)]
pub mod horizon_pe_entry {
    pub fn entry() -> mod_api::ModEntry {
        mod_api::ModEntry::new("mg_vr_box", crate::hooks())
    }
}
