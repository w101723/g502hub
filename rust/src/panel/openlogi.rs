//! Native AppKit port of OpenLogi's home, detail navigation and palette.
//! Source: AprilNEA/OpenLogi, crates/openlogi-desktop (MIT, see assets/openlogi).
use super::*;
use std::sync::OnceLock;

pub(super) const RAIL: f64 = 168.;
pub(super) const INSPECTOR: f64 = 328.;
const HEADER: f64 = 48.;
const STATUS: f64 = 32.;
pub(super) const BODY: f64 = PopoverPanel::PANEL_HEIGHT - HEADER - STATUS;
const WIDTH: f64 = PopoverPanel::PANEL_WIDTH;
pub(super) const INNER: f64 = 740.;
const CARD: f64 = INNER + 34.;
const CARD_X: f64 = RAIL + (WIDTH - RAIL - CARD) / 2.;
const THEMES: &str = include_str!("../../assets/openlogi/openlogi.json");

struct Palette {
    page: u32,
    panel: u32,
    border: u32,
    text: u32,
    muted: u32,
    primary: u32,
    selected: u32,
}

impl Palette {
    fn load(dark: bool) -> Self {
        let json: serde_json::Value = serde_json::from_str(THEMES).expect("OpenLogi themes");
        let mode = if dark { "dark" } else { "light" };
        let theme = json["themes"].as_array().unwrap().iter()
            .find(|t| t["mode"] == mode).expect("missing OpenLogi theme");
        let color = |name: &str| {
            let hex = theme["colors"][name].as_str().expect("OpenLogi color");
            u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("RGB color")
        };
        Self {
            page: color("background"),
            panel: color("group_box.background"),
            border: color("border"),
            text: color("foreground"),
            muted: color("muted.foreground"),
            primary: color(if dark { "chart_2" } else { "primary.background" }),
            selected: color("accent.background"),
        }
    }
}

static THEME: OnceLock<Palette> = OnceLock::new();

pub(super) unsafe fn configure(panel: &G502KeyPanel) {
    // Match native fields and the custom-drawn controls for the lifetime of the panel.
    let appearance: Retained<NSAppearance> = msg_send_id![panel, effectiveAppearance];
    let name: Retained<NSString> = msg_send_id![&*appearance, name];
    let dark = match std::env::var("G502HUB_THEME").as_deref() {
        Ok("dark") => true,
        Ok("light") => false,
        _ => name.to_string().contains("Dark"),
    };
    THEME.get_or_init(|| Palette::load(dark));
    let mode = if dark { NSAppearanceNameDarkAqua } else { objc2_app_kit::NSAppearanceNameAqua };
    panel.setAppearance(NSAppearance::appearanceNamed(mode).as_deref());
    panel.setBackgroundColor(Some(&page()));
}

fn theme() -> &'static Palette { THEME.get_or_init(|| Palette::load(false)) }

fn rgb(hex: u32, alpha: f64) -> Retained<NSColor> {
    let c = |shift: u32| ((hex >> shift) & 255) as f64 / 255.;
    unsafe { NSColor::colorWithSRGBRed_green_blue_alpha(c(16), c(8), c(0), alpha) }
}

pub(crate) fn page() -> Retained<NSColor> { rgb(theme().page, 1.) }
pub(crate) fn surface() -> Retained<NSColor> { rgb(theme().panel, 1.) }
pub(crate) fn line() -> Retained<NSColor> { rgb(theme().border, 1.) }
pub(crate) fn text() -> Retained<NSColor> { rgb(theme().text, 1.) }
pub(crate) fn muted() -> Retained<NSColor> { rgb(theme().muted, 1.) }
pub(crate) fn accent() -> Retained<NSColor> { rgb(theme().primary, 1.) }
pub(super) fn preview_accent() -> Retained<NSColor> { rgb(0x93c5fd, 1.) }
pub(super) fn selected_row() -> Retained<NSColor> { rgb(theme().text, 0.12) }
pub(crate) fn tint(alpha: f64) -> Retained<NSColor> { rgb(theme().selected, alpha) }

pub(super) fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

unsafe fn block(parent: &NSView, rect: NSRect, fill: &NSColor, radius: f64) -> Retained<NSBox> {
    let b = NSBox::new(MainThreadMarker::from(parent));
    b.setBoxType(NSBoxType::NSBoxCustom);
    b.setFrame(rect);
    b.setCornerRadius(radius);
    b.setFillColor(fill);
    b.setBorderWidth(if radius > 0. { 1. } else { 0. });
    b.setBorderColor(&line());
    parent.addSubview(&b);
    b
}

unsafe fn label(parent: &NSView, rect: NSRect, value: &str, size: f64, strong: bool) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(&NSString::from_str(value), MainThreadMarker::from(parent));
    let font = if strong { NSFont::boldSystemFontOfSize(size) } else { NSFont::systemFontOfSize(size) };
    let color = if strong { text() } else { muted() };
    field.setFont(Some(&font));
    field.setTextColor(Some(&color));
    field.setFrame(rect);
    parent.addSubview(&field);
    field
}

unsafe fn route(parent: &NSView, target: &PanelDispatcher, rect: NSRect, title: &str, tag: isize) -> Retained<NSButton> {
    let button = NSButton::buttonWithTitle_target_action(&NSString::from_str(title),
        Some(target), Some(sel!(navigate:)), MainThreadMarker::from(parent));
    button.setTag(tag);
    button.setBordered(false);
    button.setFrame(rect);
    parent.addSubview(&button);
    button
}

pub(super) struct Workspace {
    home: Retained<NSView>,
    card: Retained<NSButton>,
    back: Retained<NSButton>,
    pub detail: Retained<NSView>,
    pub drawer: Retained<NSBox>,
    pub stack: Retained<NSStackView>,
    pub canvas: Retained<G502MouseCanvas>,
    pub angles: Retained<NSSegmentedControl>,
    pub nav: Vec<Retained<G502NavRow>>,
    pub battery: Retained<NSTextField>,
    pub battery_icon: Retained<NSImageView>,
    pub mode: Retained<NSTextField>,
    pub connection: Retained<NSTextField>,
    pub dot: Retained<NSBox>,
    pub rate: Retained<NSTextField>,
    pub dpi: Retained<NSTextField>,
    home_link: Retained<NSTextField>,
    home_charge: Retained<NSTextField>,
    home_dot: Retained<NSBox>,
    summary: Retained<NSView>,
    summary_title: Retained<NSTextField>,
    summary_text: Retained<NSTextField>,
    summary_icon: Retained<NSImageView>,
    shortcut: Retained<NSButton>,
}

impl Workspace {
    pub(super) unsafe fn new(mtm: MainThreadMarker, panel: &G502KeyPanel, target: &PanelDispatcher) -> Self {
        let full = frame(0., 0., WIDTH, PopoverPanel::PANEL_HEIGHT);
        let root = NSView::initWithFrame(mtm.alloc(), full);
        panel.setContentView(Some(&root));
        let home = NSView::initWithFrame(mtm.alloc(), full);
        let detail = NSView::initWithFrame(mtm.alloc(), full);
        // The window background is outside the cached NSView hierarchy.
        block(&root, full, &page(), 0.);
        root.addSubview(&detail);
        root.addSubview(&home);
        for page in [&home, &detail] {
            block(page, frame(0., BODY+STATUS, WIDTH, 1.), &line(), 0.);
        }
        label(&home, frame(54., 621., 100., 25.), "设备", 18., true);
        label(&home, frame(101., 620., 160., 21.), "1 台设备", 12., false);
        label(&home, frame(894., 620., 95., 23.), "G502Hub", 14., true);
        // A single centered item, as in OpenLogi's carousel layout.
        let tile = NSView::initWithFrame(mtm.alloc(),frame((WIDTH-376.)/2.,(BODY+STATUS-296.)/2.,376.,296.));
        home.addSubview(&tile);
        block(&tile, tile.bounds(), &surface(), 12.);
        let home_dot = block(&tile, frame(18., 265., 8., 8.), &muted(), 4.);
        let home_link = label(&tile, frame(33., 257., 180., 20.), "未连接", 12., false);
        let home_charge = label(&tile, frame(238., 257., 120., 20.), "", 12., false);
        home_charge.setAlignment(NSTextAlignment::Right);
        let photo = NSImageView::initWithFrame(mtm.alloc(), frame(92., 57., 192., 196.));
        crate::mouse_canvas::with_side_image(|image| photo.setImage(Some(image)));
        tile.addSubview(&photo);
        label(&tile, frame(16., 17., 295., 24.), "G502 LIGHTSPEED", 16., true);
        label(&tile, frame(335., 16., 22., 28.), "›", 21., false);
        let card = route(&tile, target, tile.bounds(), "打开 G502 LIGHTSPEED", 3);
        let _: () = msg_send![&*card, setTransparent: true];

        let back = route(&detail, target, frame(40., 620., 34., 32.), "返回设备列表", -1);
        back.setImage(Some(&tinted_symbol("chevron.left", 15., &text())));
        back.setImagePosition(NSCellImagePosition::NSImageOnly);
        label(&detail, frame(84., 621., 395., 25.), "G502 LIGHTSPEED", 17., true);
        let battery_icon = NSImageView::initWithFrame(mtm.alloc(),frame(866.,625.,26.,20.));
        detail.addSubview(&battery_icon);
        let battery = label(&detail, frame(898.,622.,92.,23.), "未连接", 13., true);
        let mode = label(&detail, frame(728.,622.,121.,23.), "", 13., false);
        mode.setAlignment(NSTextAlignment::Right);
        block(&detail, frame(0., BODY, WIDTH, STATUS), &surface(), 0.);
        block(&detail, frame(0., BODY, WIDTH, 1.), &line(), 0.);
        let dot = block(&detail, frame(20.,592.,8.,8.), &muted(), 4.);
        let connection = label(&detail, frame(35.,584.,235.,20.), "未连接", 12., false);
        let rate = label(&detail, frame(683.,584.,150.,20.), "", 12., false);
        let dpi = label(&detail, frame(839.,584.,145.,20.), "", 12., false);
        block(&detail, frame(0.,0.,RAIL-1.,BODY), &surface(), 0.);
        block(&detail, frame(RAIL-1.,0.,1.,BODY), &line(), 0.);
        let mut nav = Vec::new();
        // Keep stable tags for menu actions and screenshot consumers.
        for (tag, (symbol,title,position)) in [
            ("cursorarrow.motionlines","指针", 1), ("lightbulb","灯光", 2),
            ("keyboard","宏与文字", 3), ("computermouse","按键", 0),
            ("square.grid.2x2","应用配置", 4), ("memorychip","板载内存", 5),
        ].into_iter().enumerate() {
            let row = G502NavRow::new(frame(12.,BODY-50.-position as f64*42.,RAIL-24.,38.),
                tag, title, tinted_symbol(symbol,16.,&muted()), tinted_symbol(symbol,16.,&text()));
            detail.addSubview(&row);
            nav.push(row);
        }

        let drawer = block(&detail, frame(CARD_X,20.,CARD,314.), &surface(), 12.);
        drawer.setContentViewMargins(NSSize::new(16., 14.));
        let stack = NSStackView::new(mtm);
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setAlignment(NSLayoutAttribute::CenterX);
        stack.setSpacing(0.);
        drawer.setContentView(Some(&stack));

        let canvas = G502MouseCanvas::new(frame(RAIL,0.,WIDTH-RAIL-INSPECTOR,512.),mtm);
        detail.addSubview(&canvas);
        let names = NSArray::from_vec(vec![NSString::from_str("顶部  G7–G11"), NSString::from_str("侧面  G4–G6")]);
        let angles = NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
            &names,NSSegmentSwitchTracking::SelectOne,Some(target),Some(sel!(onMouseViewChanged:)),mtm);
        angles.setSelectedSegment(0);
        angles.setSegmentStyle(NSSegmentStyle::Rounded);
        detail.addSubview(&angles);

        let summary = NSView::initWithFrame(mtm.alloc(), frame(CARD_X,442.,CARD,118.));
        detail.addSubview(&summary);
        block(&summary,summary.bounds(),&surface(),12.);
        let summary_icon = NSImageView::initWithFrame(mtm.alloc(),frame(20.,39.,40.,40.));
        summary.addSubview(&summary_icon);
        let summary_title = label(&summary,frame(78.,60.,475.,27.),"",18.,true);
        let summary_text = label(&summary,frame(78.,30.,560.,23.),"",13.,false);
        let shortcut = route(&summary,target,frame(624.,42.,136.,34.),"",3);
        shortcut.setBordered(true);
        Self { home, card, back, detail, drawer, stack, canvas, angles, nav, battery, battery_icon, mode,
            connection, dot, rate, dpi, home_link, home_charge, home_dot,
            summary, summary_title, summary_text, summary_icon, shortcut }
    }

    pub(super) unsafe fn update_home(&self, link: &str, charge: &str, dot: &NSColor) {
        self.home_link.setStringValue(&NSString::from_str(link));
        self.home_charge.setStringValue(&NSString::from_str(charge));
        self.home_dot.setFillColor(dot);
    }

    // Use real target/action dispatch for the two navigation controls in snapshot mode.
    pub(super) unsafe fn check_navigation(&self) {
        let nil = std::ptr::null_mut::<objc2::runtime::AnyObject>();
        let _: () = msg_send![&*self.card, performClick: nil];
        assert!(self.home.isHidden() && !self.detail.isHidden() && !self.canvas.isHidden());
        let _: () = msg_send![&*self.back, performClick: nil];
        assert!(!self.home.isHidden() && self.detail.isHidden());
    }

    pub(super) fn show_home(&self) {
        self.detail.setHidden(true);
        self.home.setHidden(false);
    }

    pub(super) unsafe fn show(&self, tab: usize) {
        self.home.setHidden(true);
        self.detail.setHidden(false);
        for (id, row) in self.nav.iter().enumerate() { row.set_selected(id == tab); }
        self.drawer.setHidden(tab == 3);
        self.canvas.setHidden(!matches!(tab,1..=3));
        self.angles.setHidden(!matches!(tab,2|3));
        self.summary.setHidden(!matches!(tab,0|4|5));
        if tab == 3 {
            self.canvas.setFrame(frame(RAIL,14.,WIDTH-RAIL-INSPECTOR,502.));
            self.angles.setFrame(frame(294.,527.,252.,32.));
        } else if matches!(tab,1|2) {
            self.drawer.setFrame(frame(CARD_X,20.,CARD,314.));
            self.canvas.setFrame(frame(RAIL,346.,WIDTH-RAIL,if tab==1 {224.} else {182.}));
            self.angles.setFrame(frame(458.,532.,252.,32.));
        } else {
            self.drawer.setFrame(frame(CARD_X,116.,CARD,314.));
            let (symbol, title, description, button, dest) = match tab {
                4 => ("square.grid.2x2","应用配置","切换到指定应用时使用独立的指针速度和按键。","全局按键",3),
                5 => ("memorychip","板载内存","读取鼠标中保存的配置，或切回由 G502Hub 控制。","配置按键",3),
                _ => ("speedometer","指针","设置全局灵敏度和报告率。也可以为不同应用单独设置。","应用配置",4),
            };
            self.summary_icon.setImage(Some(&tinted_symbol(symbol,32.,&accent())));
            self.summary_title.setStringValue(&NSString::from_str(title));
            self.summary_text.setStringValue(&NSString::from_str(description));
            self.shortcut.setTitle(&NSString::from_str(button));
            self.shortcut.setTag(dest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_openlogi_palettes_load() {
        for dark in [false,true] {
            let p = Palette::load(dark);
            assert_ne!(p.text,p.panel);
            assert_ne!(p.text,p.page);
            assert_ne!(p.muted,p.panel);
        }
    }
}
