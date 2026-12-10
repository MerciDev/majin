//! Marco de cada página: la redondea, le quita trozos y deja pasar los clics por el hueco del menú.
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, Weak},
    runtime::AnyObject,
    sel,
};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSView, NSWindowOrderingMode};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGMutablePath;
use objc2_foundation::{NSObjectProtocol, NSPoint};
use objc2_quartz_core::{CAShapeLayer, CATransaction, kCAFillRuleEvenOdd};
use objc2_web_kit::WKWebView;
use std::cell::{Cell, RefCell};

/// Todo en puntos y desde la esquina superior izquierda.
#[derive(Clone, Copy, Default)]
pub struct Forma {
    /// Dónde está la página en la ventana.
    pub zona: [f64; 4],
    pub radio: f64,
    /// Lo que se le quita por la izquierda y por la derecha.
    pub cortes: (f64, f64),
    /// Hueco del menú, desde la esquina de la página: x, y, ancho, alto y radio.
    pub hueco: Option<[f64; 5]>,
    /// Cuánto se ha movido la página por detrás de su marco.
    pub desplazo: (f64, f64),
    pub tapada: bool,
}

pub struct Datos {
    forma: Cell<Forma>,
    vista: RefCell<Weak<WKWebView>>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "MajinMarco"]
    #[ivars = Datos]
    pub struct Marco;

    unsafe impl NSObjectProtocol for Marco {}

    impl Marco {
        #[unsafe(method_id(hitTest:))]
        fn toca(&self, p: NSPoint) -> Option<Retained<NSView>> {
            self.bajo(p)
        }

        /// La página se va al cerrarse o, un rato, a la pantalla completa de WebKit, que deja otra vista en su sitio.
        #[unsafe(method(willRemoveSubview:))]
        fn se_va(&self, v: &NSView) {
            unsafe {
                let _: () = msg_send![super(self), willRemoveSubview: v];
                let _: () = msg_send![self, performSelector: sel!(recoger), withObject: std::ptr::null::<AnyObject>(), afterDelay: 0.0f64];
            }
        }

        #[unsafe(method(recoger))]
        fn recoger(&self) {
            if self.subviews().is_empty() {
                self.removeFromSuperview();
            } else {
                self.aplicar();
            }
        }
    }
);

impl Marco {
    fn es(&self, v: &NSView) -> bool {
        std::ptr::eq(v as *const NSView as *const u8, self as *const Self as *const u8)
    }

    /// Lo que hay en un punto, si no está tapado ni en el hueco.
    fn bajo(&self, p: NSPoint) -> Option<Retained<NSView>> {
        let f = self.ivars().forma.get();
        if f.tapada {
            return None;
        }
        if let Some([x, y, ancho, alto, _]) = f.hueco {
            let d = self.frame().origin;
            // El punto llega desde la esquina inferior izquierda.
            let (px, py) = (p.x - d.x + f.cortes.0, f.zona[3] - (p.y - d.y));
            if px >= x && px < x + ancho && py >= y && py < y + alto {
                return None;
            }
        }
        let v: Option<Retained<NSView>> = unsafe { msg_send![super(self), hitTest: p] };
        v.filter(|v| !self.es(v))
    }

    /// Mete la página en un marco, en la misma ventana.
    pub fn poner(v: &WKWebView, mtm: MainThreadMarker) {
        let (Some(padre), Some(ventana)) = (unsafe { v.superview() }, v.window()) else { return };
        let con_foco = ventana.firstResponder().is_some_and(|r| std::ptr::eq(Retained::as_ptr(&r) as *const u8, v as *const WKWebView as *const u8));
        let t = v.frame().size;
        let forma = Forma { zona: [0.0, 0.0, t.width, t.height], tapada: true, ..Forma::default() };
        let m = Self::alloc(mtm).set_ivars(Datos { forma: Cell::new(forma), vista: RefCell::new(Weak::from(v)) });
        let m: Retained<Self> = unsafe { msg_send![super(m), initWithFrame: CGRect::new(CGPoint::new(0.0, 0.0), t)] };
        m.setWantsLayer(true);
        m.setAutoresizesSubviews(false);
        m.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        padre.addSubview(&m);
        m.addSubview(v);
        if con_foco {
            ventana.makeFirstResponder(Some(v));
        }
        m.aplicar();
    }

    /// A pantalla completa la página está en otra ventana y no tiene marco.
    pub fn de(v: &WKWebView) -> Option<Retained<Self>> {
        unsafe { v.superview() }?.downcast::<Self>().ok()
    }

    pub fn cambiar(&self, f: impl FnOnce(&mut Forma)) {
        let mut n = self.ivars().forma.get();
        f(&mut n);
        self.ivars().forma.set(n);
        self.aplicar();
    }

    /// Encima de las demás páginas.
    pub fn subir(&self) {
        let Some(padre) = (unsafe { self.superview() }) else { return };
        if padre.subviews().lastObject().is_some_and(|u| !self.es(&u)) {
            padre.addSubview_positioned_relativeTo(self, NSWindowOrderingMode::Above, None);
        }
    }

    fn aplicar(&self) {
        let Some(padre) = (unsafe { self.superview() }) else { return };
        let f = self.ivars().forma.get();
        let [x, y, ancho, alto] = f.zona;
        let rect = |x: f64, y: f64, w: f64, h: f64| CGRect::new(CGPoint::new(x, y), CGSize::new(w.max(0.0), h.max(0.0)));
        let visible = rect(x + f.cortes.0, padre.bounds().size.height - y - alto, ancho - f.cortes.0 - f.cortes.1, alto);
        // Sin esto, cada cambio de las capas se animaría por su cuenta.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        if self.frame() != visible {
            self.setFrame(visible);
        }
        self.setAlphaValue(if f.tapada { 0.0 } else { 1.0 });
        if let Some(v) = self.ivars().vista.borrow().load()
            && unsafe { v.superview() }.is_some_and(|s| self.es(&s))
        {
            let dentro = rect(f.desplazo.0 - f.cortes.0, -f.desplazo.1, ancho, alto);
            if v.frame() != dentro {
                v.setFrame(dentro);
            }
        }
        if let Some(capa) = self.layer() {
            capa.setCornerRadius(f.radio);
            capa.setMasksToBounds(true);
            let mascara = f.hueco.filter(|h| h[2] > 0.0 && h[3] > 0.0).map(|[hx, hy, w, h, r]| {
                let todo = rect(0.0, 0.0, visible.size.width, visible.size.height);
                let r = r.min(w / 2.0).min(h / 2.0);
                let camino = CGMutablePath::new();
                let m = CAShapeLayer::new();
                unsafe {
                    CGMutablePath::add_rect(Some(&camino), std::ptr::null(), todo);
                    CGMutablePath::add_rounded_rect(Some(&camino), std::ptr::null(), rect(hx - f.cortes.0, alto - hy - h, w, h), r, r);
                    m.setFillRule(kCAFillRuleEvenOdd);
                }
                m.setFrame(todo);
                m.setPath(Some(&camino));
                m
            });
            unsafe { capa.setMask(mascara.as_deref().map(|m| &**m)) };
        }
        CATransaction::commit();
    }
}
