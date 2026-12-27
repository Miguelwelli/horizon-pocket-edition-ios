//! MG VR Box 0.2.0 — mod cliente nativo para o Horizon 26.3 (iPhone).
//!
//! Novidades desta versao (pedido do Miguel, 2026-12-26):
//! - Rastreamento de mao com Apple Vision (`VNDetectHumanHandPoseRequest`)
//!   pela camera traseira: esqueleto e cursor desenhados nas duas metades
//!   da tela, pinca (polegar + indicador) = clique.
//! - Os slots (hotbar) saem de baixo e vao para a regiao do braco: uma
//!   grade 3x3 no canto inferior direito de cada metade, com os itens de
//!   verdade do inventario. A hotbar de baixo e escondida de verdade
//!   (`gui_layer_pre` cancela a camada `minecraft:hotbar`). Escolher um
//!   slot: mover a mao rastreada ate ele e pincar — chama
//!   `ClientHost::select_hotbar_slot`, a mesma troca das teclas 1-9.
//! - Continua: mira em cada metade (1/4 e 3/4 da largura) e divisoria
//!   preta no meio cobrindo a mira original.
//!
//! Quem duplica a imagem do mundo continua sendo o shader pack
//! (`mg-vr-box-duplica-tela-*.zip`); HUD/menus nao duplicam pelo shader,
//! por isso este mod desenha tudo duas vezes, uma em cada metade.
//!
//! Limites honestos: rastreamento 2D (sem profundidade real do braco);
//! uma mao so (a que escolhe — os slots ficam fixos na regiao do braco);
//! precisa de luz e da mao na frente do VR Box, onde a camera traseira
//! enxerga; mesma imagem nos dois olhos (sem stereo de verdade).
//! Fora do iOS nao ha camera: ficam a mira, a divisoria e os slots no
//! braco (selecionaveis pelas teclas/controle como sempre).

use std::sync::Mutex;

use mod_api::{ClientHost, ClientTickPreEvent, Flow, GuiLayerPostEvent, GuiLayerPreEvent, Hooks};

/// Tamanho de cada slot da grade do braco, em pixels de GUI.
const SLOT: f32 = 22.0;
/// Espaco entre slots.
const GAP: f32 = 2.0;
/// Lado total da grade 3x3.
const GRADE: f32 = SLOT * 3.0 + GAP * 2.0;
/// Distancia da grade ate as bordas direita e de baixo de cada metade.
const MARGEM: f32 = 8.0;

#[derive(Default)]
struct State {
    /// A pinca estava fechada no tick passado (para clicar so na borda).
    pinca_antes: bool,
}

#[derive(Default)]
struct Mod {
    state: Mutex<State>,
}

/// Canto superior esquerdo da grade de slots numa metade que comeca em
/// `half_x` e tem `half_w` de largura, numa tela de altura `h`.
/// Fica no canto inferior direito da metade: a regiao onde o braco e o
/// item na mao aparecem.
fn grade_origem(half_x: f32, half_w: f32, h: f32) -> [f32; 2] {
    [half_x + half_w - MARGEM - GRADE, h - MARGEM - GRADE]
}

/// Qual slot (0..9) esta sob o ponto (`x`, `y`) dentro de uma metade,
/// ou `None` se o ponto esta fora da grade.
fn slot_sob(half_x: f32, half_w: f32, h: f32, x: f32, y: f32) -> Option<u8> {
    let [gx, gy] = grade_origem(half_x, half_w, h);
    let dx = x - gx;
    let dy = y - gy;
    if dx < 0.0 || dy < 0.0 || dx >= GRADE || dy >= GRADE {
        return None;
    }
    let col = (dx / (SLOT + GAP)) as usize;
    let row = (dy / (SLOT + GAP)) as usize;
    if col > 2 || row > 2 {
        return None;
    }
    // Ordem da hotbar: fileira de cima = slots 1-3, meio = 4-6, baixo = 7-9.
    Some((row * 3 + col) as u8)
}

/// Desenha uma mira simples (cruz) centrada em (`cx`, `cy`), em pixels de GUI.
fn crosshair(draw: &mut dyn mod_api::DrawContext, cx: f32, cy: f32) {
    draw.fill([cx - 8.0, cy - 2.0, 16.0, 4.0], 0xAA00_0000);
    draw.fill([cx - 2.0, cy - 8.0, 4.0, 16.0], 0xAA00_0000);
    draw.fill([cx - 7.0, cy - 1.0, 14.0, 2.0], 0xFFFF_FFFF);
    draw.fill([cx - 1.0, cy - 7.0, 2.0, 14.0], 0xFFFF_FFFF);
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    /// Esconde a hotbar de baixo: os slots agora moram no braco.
    fn gui_layer_pre(&self, _host: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if event.layer == "minecraft:hotbar" {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    /// Uma vez por tick: liga a camera (primeira vez) e transforma a
    /// pinca em clique de escolha de slot.
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        if !host.playing() {
            return;
        }
        mao::ligar();
        let Some(mao) = mao::estado() else {
            if let Ok(mut s) = self.state.lock() {
                s.pinca_antes = false;
            }
            return;
        };
        let clicou = mao.pinca
            && self
                .state
                .lock()
                .map(|mut s| !std::mem::replace(&mut s.pinca_antes, true))
                .unwrap_or(false);
        if !mao.pinca {
            if let Ok(mut s) = self.state.lock() {
                s.pinca_antes = false;
            }
        }
        if !clicou {
            return;
        }
        // O cursor da mao vive em coordenadas de uma metade (0..1 nos dois
        // eixos, origem no canto superior esquerdo). A grade do braco fica
        // no canto inferior direito da metade, entao o clique so escolhe
        // slot se a ponta do indicador estiver sobre a grade. A geometria
        // aqui usa uma metade "unitaria" (largura 1, altura 1) escalada
        // pela proporcao real guardada no desenho; para nao depender dela,
        // a grade e tratada em fracoes da metade: ela ocupa os ultimos
        // ~28% da largura e ~42% da altura de uma metade tipica de iPhone
        // em paisagem. O desenho usa os mesmos numeros em pixels de GUI.
        if let Some(slot) = slot_fracao(mao.indicador) {
            let _ = host.select_hotbar_slot(slot);
        }
    }

    /// Desenha, em cada metade: mira, slots no braco, esqueleto e cursor
    /// da mao. Roda logo depois da camada da mira do jogo.
    fn gui_layer_post(&self, host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer != "minecraft:crosshair" {
            return;
        }
        let [w, h] = event.draw.size();
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let half_w = w / 2.0;

        // Divisoria preta no meio: separa os dois olhos e cobre a mira
        // original, que fica bem no centro da tela.
        event.draw.fill([half_w - 8.0, 0.0, 16.0, h], 0xFF00_0000);

        // Inventario e slot atual, para desenhar os itens de verdade.
        let player = host.local_player();
        let inventory = player
            .as_ref()
            .and_then(|p| p.inventory(host))
            .unwrap_or_default();
        let selecionado = player
            .as_ref()
            .and_then(|p| p.selected_slot(host))
            .unwrap_or(0);

        let mao = mao::estado();

        for half_x in [0.0, half_w] {
            crosshair(event.draw, half_x + half_w / 2.0, h / 2.0);

            // Grade 3x3 de slots na regiao do braco.
            let [gx, gy] = grade_origem(half_x, half_w, h);
            for slot in 0..9usize {
                let col = (slot % 3) as f32;
                let row = (slot / 3) as f32;
                let x = gx + col * (SLOT + GAP);
                let y = gy + row * (SLOT + GAP);
                // Fundo do slot; o selecionado ganha borda branca.
                event
                    .draw
                    .fill([x, y, SLOT, SLOT], 0xAA1A_1A1A);
                if slot == selecionado {
                    event.draw.fill([x - 1.0, y - 1.0, SLOT + 2.0, 1.0], 0xFFFF_FFFF);
                    event
                        .draw
                        .fill([x - 1.0, y + SLOT, SLOT + 2.0, 1.0], 0xFFFF_FFFF);
                    event.draw.fill([x - 1.0, y, 1.0, SLOT], 0xFFFF_FFFF);
                    event.draw.fill([x + SLOT, y, 1.0, SLOT], 0xFFFF_FFFF);
                }
                if let Some(stack) = inventory.get(slot) {
                    event
                        .draw
                        .item_stack(stack, [x + 3.0, y + 3.0], SLOT - 6.0);
                }
            }

            // Esqueleto e cursor da mao rastreada.
            if let Some(mao) = &mao {
                let px = |p: [f32; 2]| [half_x + p[0] * half_w, p[1] * h];
                for par in mao::OSSOS {
                    let (Some(a), Some(b)) = (mao.pontos.get(par[0]), mao.pontos.get(par[1]))
                    else {
                        continue;
                    };
                    let [ax, ay] = px(*a);
                    let [bx, by] = px(*b);
                    // Linha grossa aproximada por quadradinhos ao longo dela.
                    let passos = 12;
                    for i in 0..=passos {
                        let t = i as f32 / passos as f32;
                        event.draw.fill(
                            [ax + (bx - ax) * t - 1.0, ay + (by - ay) * t - 1.0, 2.0, 2.0],
                            0xCC2E_CC71,
                        );
                    }
                }
                for p in &mao.pontos {
                    let [x, y] = px(*p);
                    event.draw.fill([x - 2.0, y - 2.0, 4.0, 4.0], 0xFF2E_CC71);
                }
                // Cursor na ponta do indicador: verde aberto, amarelo na pinca.
                let [cx, cy] = px(mao.indicador);
                let cor = if mao.pinca { 0xFFF1_C40F } else { 0xFF2E_CC71 };
                event.draw.fill([cx - 5.0, cy - 1.0, 10.0, 2.0], cor);
                event.draw.fill([cx - 1.0, cy - 5.0, 2.0, 10.0], cor);
            }
        }
    }
}

/// Qual slot esta sob o cursor da mao, em fracoes de uma metade
/// (x: 0 esquerda..1 direita, y: 0 cima..1 baixo). A grade desenhada em
/// pixels de GUI ocupa, numa metade tipica de iPhone em paisagem
/// (~390x360 px de GUI), x de ~0.80 a 0.98 e y de ~0.75 a 0.98; estes
/// numeros sao a mesma grade em fracao, com uma folga para o clique
/// nao precisar ser perfeito.
fn slot_fracao(p: [f32; 2]) -> Option<u8> {
    const X0: f32 = 0.78;
    const X1: f32 = 0.99;
    const Y0: f32 = 0.72;
    const Y1: f32 = 0.99;
    if p[0] < X0 || p[0] > X1 || p[1] < Y0 || p[1] > Y1 {
        return None;
    }
    let col = ((p[0] - X0) / (X1 - X0) * 3.0) as usize;
    let row = ((p[1] - Y0) / (Y1 - Y0) * 3.0) as usize;
    Some((row.min(2) * 3 + col.min(2)) as u8)
}

/// Estado da mao rastreada, em coordenadas de uma metade da tela
/// (0..1, origem no canto superior esquerdo).
pub struct Mao {
    /// 21 pontos da mao, na ordem de `mao::JUNTAS`.
    pub pontos: Vec<[f32; 2]>,
    /// Ponta do indicador (o cursor).
    pub indicador: [f32; 2],
    /// Polegar encostando no indicador.
    pub pinca: bool,
}

/// Rastreamento de mao com Apple Vision, sem nenhuma dependencia: so FFI
/// com o runtime do Objective-C, igual o prototipo do giroscopio faz com
/// o CoreMotion. A camera traseira entrega quadros; cada ~3 quadros um
/// `VNDetectHumanHandPoseRequest` le os 21 pontos da mao e guarda o
/// resultado num estado compartilhado que o desenho e o tick leem.
///
/// A permissao de camera: a chave `NSCameraUsageDescription` ja esta no
/// Info.plist da nossa versao; na primeira vez que a sessao comeca, o iOS
/// mostra o pedido e o Miguel toca Permitir.
#[cfg(target_os = "ios")]
mod mao {
    use super::Mao;
    use std::ffi::{c_char, c_void, CString};
    use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering};
    use std::sync::Mutex;

    /// Pares de pontos ligados no desenho do esqueleto (indices em JUNTAS).
    pub const OSSOS: [[usize; 2]; 20] = [
        [0, 1], [1, 2], [2, 3], [3, 4],       // polegar
        [0, 5], [5, 6], [6, 7], [7, 8],       // indicador
        [5, 9], [9, 10], [10, 11], [11, 12],  // medio
        [9, 13], [13, 14], [14, 15], [15, 16], // anelar
        [13, 17], [17, 18], [18, 19], [19, 20], // minimo
    ];

    /// Nomes das juntas do Vision, na ordem dos pontos guardados.
    const JUNTAS: [&str; 21] = [
        "VNHumanHandPoseObservationJointNameWrist",
        "VNHumanHandPoseObservationJointNameThumbCMC",
        "VNHumanHandPoseObservationJointNameThumbMP",
        "VNHumanHandPoseObservationJointNameThumbIP",
        "VNHumanHandPoseObservationJointNameThumbTip",
        "VNHumanHandPoseObservationJointNameIndexMCP",
        "VNHumanHandPoseObservationJointNameIndexPIP",
        "VNHumanHandPoseObservationJointNameIndexDIP",
        "VNHumanHandPoseObservationJointNameIndexTip",
        "VNHumanHandPoseObservationJointNameMiddleMCP",
        "VNHumanHandPoseObservationJointNameMiddlePIP",
        "VNHumanHandPoseObservationJointNameMiddleDIP",
        "VNHumanHandPoseObservationJointNameMiddleTip",
        "VNHumanHandPoseObservationJointNameRingMCP",
        "VNHumanHandPoseObservationJointNameRingPIP",
        "VNHumanHandPoseObservationJointNameRingDIP",
        "VNHumanHandPoseObservationJointNameRingTip",
        "VNHumanHandPoseObservationJointNameLittleMCP",
        "VNHumanHandPoseObservationJointNameLittlePIP",
        "VNHumanHandPoseObservationJointNameLittleDIP",
        "VNHumanHandPoseObservationJointNameLittleTip",
    ];

    #[link(name = "AVFoundation", kind = "framework")]
    #[link(name = "Vision", kind = "framework")]
    #[link(name = "CoreMedia", kind = "framework")]
    #[link(name = "CoreVideo", kind = "framework")]
    unsafe extern "C" {}

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CGPoint {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CMTime {
        value: i64,
        timescale: i32,
        flags: u32,
        epoch: i64,
    }

    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
        fn objc_allocateClassPair(
            superclass: *mut c_void,
            name: *const c_char,
            extra: usize,
        ) -> *mut c_void;
        fn class_addMethod(
            cls: *mut c_void,
            sel: *mut c_void,
            imp: *mut c_void,
            types: *const c_char,
        ) -> bool;
        fn objc_registerClassPair(cls: *mut c_void);
        fn dispatch_queue_create(label: *const c_char, attr: *mut c_void) -> *mut c_void;
        fn CMSampleBufferGetImageBuffer(sample: *mut c_void) -> *mut c_void;
        fn CMSampleBufferGetPresentationTimeStamp(sample: *mut c_void) -> CMTime;
        // Constantes dos frameworks (NSString/CFString exportados).
        static AVMediaTypeVideo: *mut c_void;
        static AVCaptureSessionPreset640x480: *mut c_void;
        static kCVPixelBufferPixelFormatTypeKey: *mut c_void;
    }

    type MsgObj = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type MsgObjObj = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
    type MsgBool = unsafe extern "C" fn(*mut c_void, *mut c_void) -> bool;
    type MsgBoolObj =
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> bool;
    type MsgVoid = unsafe extern "C" fn(*mut c_void, *mut c_void);
    type MsgVoidObj = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);
    type MsgVoidBool = unsafe extern "C" fn(*mut c_void, *mut c_void, bool);
    type MsgVoidIsize = unsafe extern "C" fn(*mut c_void, *mut c_void, isize);
    type MsgIsize = unsafe extern "C" fn(*mut c_void, *mut c_void) -> isize;
    type MsgF32 = unsafe extern "C" fn(*mut c_void, *mut c_void) -> f32;
    type MsgPoint = unsafe extern "C" fn(*mut c_void, *mut c_void) -> CGPoint;

    fn sel(name: &str) -> *mut c_void {
        let c = CString::new(name).expect("seletor sem NUL");
        unsafe { sel_registerName(c.as_ptr()) }
    }

    fn class(name: &str) -> *mut c_void {
        let c = CString::new(name).expect("classe sem NUL");
        unsafe { objc_getClass(c.as_ptr()) }
    }

    /// Ultima mao lida e quando (ms no relogio do quadro). Sem mao nova
    /// por mais de 0,5 s, o estado some da tela.
    static ESTADO: Mutex<Option<(Mao, u64)>> = Mutex::new(None);
    static LIGADO: AtomicBool = AtomicBool::new(false);
    static ULTIMO_MS: AtomicU64 = AtomicU64::new(0);
    /// Sessao/delegado/fila vivem o tempo do app (nunca liberados).
    static SESSAO: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    /// Liga a camera uma unica vez. Chamado do tick do jogo; a sessao
    /// comeca numa thread propria para nao travar o jogo (e e ai que o
    /// iOS mostra o pedido de permissao de camera na primeira vez).
    pub fn ligar() {
        if LIGADO.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(|| unsafe { montar_sessao() });
    }

    /// A mao mais recente, se foi vista ha pouco.
    pub fn estado() -> Option<Mao> {
        let guard = ESTADO.lock().ok()?;
        let (mao, quando) = guard.as_ref()?;
        let agora = ULTIMO_MS.load(Ordering::SeqCst);
        if agora.saturating_sub(*quando) > 500 {
            return None;
        }
        Some(Mao {
            pontos: mao.pontos.clone(),
            indicador: mao.indicador,
            pinca: mao.pinca,
        })
    }

    /// Monta AVCaptureSession (camera traseira, 640x480, BGRA) com o
    /// delegado que roda o Vision. Qualquer falha deixa o mod sem mao,
    /// mas o resto (mira, slots) continua.
    unsafe fn montar_sessao() {
        let msg_obj: MsgObj = std::mem::transmute(objc_msgSend as *const ());
        let msg_obj_obj: MsgObjObj = std::mem::transmute(objc_msgSend as *const ());
        let msg_void_obj: MsgVoidObj = std::mem::transmute(objc_msgSend as *const ());
        let msg_bool_obj: MsgBoolObj = std::mem::transmute(objc_msgSend as *const ());

        // Delegado: classe criada na hora, com o metodo de quadro novo.
        let nsobject = class("NSObject");
        if nsobject.is_null() {
            return;
        }
        let nome = CString::new("MGVisionDelegate").expect("nome sem NUL");
        let mut delegate_cls = class("MGVisionDelegate");
        if delegate_cls.is_null() {
            delegate_cls = objc_allocateClassPair(nsobject, nome.as_ptr(), 0);
            if delegate_cls.is_null() {
                return;
            }
            let tipos = CString::new("v@:@@@").expect("tipos sem NUL");
            class_addMethod(
                delegate_cls,
                sel("captureOutput:didOutputSampleBuffer:fromConnection:"),
                quadro_novo as *mut c_void,
                tipos.as_ptr(),
            );
            objc_registerClassPair(delegate_cls);
        }
        let delegate = msg_obj(delegate_cls, sel("new"));
        if delegate.is_null() {
            return;
        }

        let device_cls = class("AVCaptureDevice");
        let session_cls = class("AVCaptureSession");
        let input_cls = class("AVCaptureDeviceInput");
        let output_cls = class("AVCaptureVideoDataOutput");
        if device_cls.is_null() || session_cls.is_null() || input_cls.is_null() || output_cls.is_null()
        {
            return;
        }
        let device = msg_obj_obj(device_cls, sel("defaultDeviceWithMediaType:"), AVMediaTypeVideo);
        if device.is_null() {
            return;
        }
        // deviceInputWithDevice:error: — erro ignorado (null = sem camera).
        type MsgInput = unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
            *mut *mut c_void,
        ) -> *mut c_void;
        let msg_input: MsgInput = std::mem::transmute(objc_msgSend as *const ());
        let input = msg_input(
            input_cls,
            sel("deviceInputWithDevice:error:"),
            device,
            std::ptr::null_mut(),
        );
        if input.is_null() {
            return;
        }
        let session = msg_obj(session_cls, sel("new"));
        let output = msg_obj(output_cls, sel("new"));
        if session.is_null() || output.is_null() {
            return;
        }
        msg_void_obj(
            session,
            sel("setSessionPreset:"),
            AVCaptureSessionPreset640x480,
        );

        // Formato BGRA, o que o Vision le direto do pixel buffer.
        let number_cls = class("NSNumber");
        let dict_cls = class("NSDictionary");
        if !number_cls.is_null() && !dict_cls.is_null() {
            type MsgNumber =
                unsafe extern "C" fn(*mut c_void, *mut c_void, u32) -> *mut c_void;
            let msg_number: MsgNumber = std::mem::transmute(objc_msgSend as *const ());
            // kCVPixelFormatType_32BGRA = 'BGRA'
            let formato = msg_number(number_cls, sel("numberWithUnsignedInt:"), 0x4247_5241);
            type MsgDict = unsafe extern "C" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                *mut c_void,
            ) -> *mut c_void;
            let msg_dict: MsgDict = std::mem::transmute(objc_msgSend as *const ());
            let settings = msg_dict(
                dict_cls,
                sel("dictionaryWithObject:forKey:"),
                formato,
                kCVPixelBufferPixelFormatTypeKey,
            );
            if !settings.is_null() {
                msg_void_obj(output, sel("setVideoSettings:"), settings);
            }
        }
        let msg_void_bool: MsgVoidBool = std::mem::transmute(objc_msgSend as *const ());
        msg_void_bool(output, sel("setAlwaysDiscardsLateVideoFrames:"), true);

        let label = CString::new("mg.vision").expect("label sem NUL");
        let queue = dispatch_queue_create(label.as_ptr(), std::ptr::null_mut());
        type MsgDelegate = unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
            *mut c_void,
        );
        let msg_delegate: MsgDelegate = std::mem::transmute(objc_msgSend as *const ());
        msg_delegate(
            output,
            sel("setSampleBufferDelegate:queue:"),
            delegate,
            queue,
        );

        let msg_void: MsgVoid = std::mem::transmute(objc_msgSend as *const ());
        msg_void(session, sel("beginConfiguration"));
        if msg_bool_obj(session, sel("canAddInput:"), input) {
            msg_void_obj(session, sel("addInput:"), input);
        }
        if msg_bool_obj(session, sel("canAddOutput:"), output) {
            msg_void_obj(session, sel("addOutput:"), output);
        }
        msg_void(session, sel("commitConfiguration"));

        // Paisagem: o celular fica deitado no VR Box. Orientacao da
        // conexao = landscapeRight (3), para o quadro ja vir deitado e
        // os pontos do Vision baterem com a tela.
        let connection = msg_obj_obj(output, sel("connectionWithMediaType:"), AVMediaTypeVideo);
        if !connection.is_null() {
            let msg_bool: MsgBool = std::mem::transmute(objc_msgSend as *const ());
            if msg_bool(connection, sel("isVideoOrientationSupported")) {
                let msg_void_isize: MsgVoidIsize =
                    std::mem::transmute(objc_msgSend as *const ());
                msg_void_isize(connection, sel("setVideoOrientation:"), 3);
            }
            if msg_bool(connection, sel("isVideoMirroringSupported")) {
                msg_void_bool(connection, sel("setVideoMirrored:"), false);
            }
        }

        SESSAO.store(session, Ordering::SeqCst);
        msg_void(session, sel("startRunning"));
    }

    /// Quadro novo da camera (thread da fila mg.vision): roda o Vision
    /// no maximo a cada ~66 ms e guarda os pontos da mao.
    unsafe extern "C" fn quadro_novo(
        _this: *mut c_void,
        _sel: *mut c_void,
        _output: *mut c_void,
        sample: *mut c_void,
        _connection: *mut c_void,
    ) {
        if sample.is_null() {
            return;
        }
        let tempo = CMSampleBufferGetPresentationTimeStamp(sample);
        if tempo.timescale <= 0 {
            return;
        }
        let ms = (tempo.value as i128 * 1000 / tempo.timescale as i128) as u64;
        ULTIMO_MS.store(ms, Ordering::SeqCst);
        static ULTIMA_LEITURA: AtomicU64 = AtomicU64::new(0);
        if ms.saturating_sub(ULTIMA_LEITURA.load(Ordering::SeqCst)) < 66 {
            return;
        }
        ULTIMA_LEITURA.store(ms, Ordering::SeqCst);

        let pixel = CMSampleBufferGetImageBuffer(sample);
        if pixel.is_null() {
            return;
        }
        // Pool proprio: esta thread nao tem um do run loop.
        let msg_obj: MsgObj = std::mem::transmute(objc_msgSend as *const ());
        let pool_cls = class("NSAutoreleasePool");
        let pool = if pool_cls.is_null() {
            std::ptr::null_mut()
        } else {
            msg_obj(pool_cls, sel("new"))
        };

        ler_mao(pixel, ms);

        if !pool.is_null() {
            let msg_void: MsgVoid = std::mem::transmute(objc_msgSend as *const ());
            msg_void(pool, sel("drain"));
        }
    }

    /// Um pedido do Vision sobre o quadro; guarda a mao se achou uma.
    unsafe fn ler_mao(pixel: *mut c_void, ms: u64) {
        let msg_obj: MsgObj = std::mem::transmute(objc_msgSend as *const ());
        let msg_void: MsgVoid = std::mem::transmute(objc_msgSend as *const ());

        let request_cls = class("VNDetectHumanHandPoseRequest");
        let handler_cls = class("VNImageRequestHandler");
        if request_cls.is_null() || handler_cls.is_null() {
            return;
        }
        let request = msg_obj(request_cls, sel("new"));
        if request.is_null() {
            return;
        }
        // Uma mao so: a que escolhe os slots.
        let msg_void_isize: MsgVoidIsize = std::mem::transmute(objc_msgSend as *const ());
        msg_void_isize(request, sel("setMaximumHandCount:"), 1);

        // initWithCVPixelBuffer:orientation:options: — orientacao "up" (1)
        // porque a conexao da camera ja entrega o quadro deitado.
        let handler_alloc = msg_obj(handler_cls, sel("alloc"));
        type MsgInit = unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
            u32,
            *mut c_void,
        ) -> *mut c_void;
        let msg_init: MsgInit = std::mem::transmute(objc_msgSend as *const ());
        let handler = msg_init(
            handler_alloc,
            sel("initWithCVPixelBuffer:orientation:options:"),
            pixel,
            1,
            std::ptr::null_mut(),
        );
        if handler.is_null() {
            msg_void(request, sel("release"));
            return;
        }
        let array_cls = class("NSArray");
        let msg_obj_obj: MsgObjObj = std::mem::transmute(objc_msgSend as *const ());
        let pedidos = msg_obj_obj(array_cls, sel("arrayWithObject:"), request);
        type MsgPerform = unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
            *mut *mut c_void,
        ) -> bool;
        let msg_perform: MsgPerform = std::mem::transmute(objc_msgSend as *const ());
        let ok = msg_perform(
            handler,
            sel("performRequests:error:"),
            pedidos,
            std::ptr::null_mut(),
        );
        if ok {
            guardar_resultado(request, ms);
        }
        msg_void(handler, sel("release"));
        msg_void(request, sel("release"));
    }

    /// Le os 21 pontos da primeira mao do resultado e guarda no estado.
    unsafe fn guardar_resultado(request: *mut c_void, ms: u64) {
        let msg_obj: MsgObj = std::mem::transmute(objc_msgSend as *const ());
        let results = msg_obj(request, sel("results"));
        if results.is_null() {
            return;
        }
        let msg_isize: MsgIsize = std::mem::transmute(objc_msgSend as *const ());
        if msg_isize(results, sel("count")) < 1 {
            return;
        }
        type MsgAt = unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void;
        let msg_at: MsgAt = std::mem::transmute(objc_msgSend as *const ());
        let obs = msg_at(results, sel("objectAtIndex:"), 0);
        if obs.is_null() {
            return;
        }
        // As constantes de junta sao NSString exportados pelo Vision;
        // busca pelo nome do simbolo nao existe em runtime, entao lemos
        // os valores pelos nomes conhecidos via dlsym.
        let mut pontos: Vec<[f32; 2]> = Vec::with_capacity(21);
        for nome in JUNTAS {
            let Some(p) = ponto_da_junta(obs, nome) else {
                return;
            };
            pontos.push(p);
        }
        let polegar = pontos[4];
        let indicador = pontos[8];
        let dx = polegar[0] - indicador[0];
        let dy = polegar[1] - indicador[1];
        // Pinca: pontas a menos de ~4,5% da largura da imagem.
        let pinca = dx * dx + dy * dy < 0.045 * 0.045;
        if let Ok(mut guard) = ESTADO.lock() {
            *guard = Some((
                Mao {
                    pontos,
                    indicador,
                    pinca,
                },
                ms,
            ));
        }
    }

    /// Um ponto da mao: `recognizedPointForJointName:error:` devolve um
    /// VNRecognizedPoint com `location` (0..1, origem embaixo a esquerda)
    /// e `confidence`. Convertemos para origem em cima a esquerda.
    unsafe fn ponto_da_junta(obs: *mut c_void, simbolo: &str) -> Option<[f32; 2]> {
        let junta = constante(simbolo)?;
        type MsgJoint = unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
            *mut *mut c_void,
        ) -> *mut c_void;
        let msg_joint: MsgJoint = std::mem::transmute(objc_msgSend as *const ());
        let ponto = msg_joint(
            obs,
            sel("recognizedPointForJointName:error:"),
            junta,
            std::ptr::null_mut(),
        );
        if ponto.is_null() {
            return None;
        }
        let msg_f32: MsgF32 = std::mem::transmute(objc_msgSend as *const ());
        if msg_f32(ponto, sel("confidence")) < 0.3 {
            return None;
        }
        let msg_point: MsgPoint = std::mem::transmute(objc_msgSend as *const ());
        let loc = msg_point(ponto, sel("location"));
        Some([loc.x as f32, 1.0 - loc.y as f32])
    }

    /// Valor de uma constante NSString exportada por um framework
    /// (ex.: as juntas do Vision), achada com dlsym.
    unsafe fn constante(simbolo: &str) -> Option<*mut c_void> {
        unsafe extern "C" {
            fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
        }
        let c = CString::new(simbolo).ok()?;
        // RTLD_DEFAULT = -2 no Darwin.
        let endereco = dlsym(-2isize as *mut c_void, c.as_ptr());
        if endereco.is_null() {
            return None;
        }
        let valor = *(endereco as *const *mut c_void);
        if valor.is_null() {
            None
        } else {
            Some(valor)
        }
    }
}

#[cfg(not(target_os = "ios"))]
mod mao {
    use super::Mao;

    pub const OSSOS: [[usize; 2]; 20] = [[0, 0]; 20];

    /// Fora do iPhone nao ha Vision nem camera traseira: sem mao.
    pub fn ligar() {}

    pub fn estado() -> Option<Mao> {
        None
    }
}
