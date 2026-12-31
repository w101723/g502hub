//! OpenLogi-style button inspector and the profile and device settings cards.
use super::*;
use crate::{config::{self, Config}, macro_engine::G_KEYS, menubar::dispatch_menu_action};
use anyhow::{ensure,Result};
use std::sync::Mutex;

type Field = Retained<NSTextField>;
type Segments = Retained<NSSegmentedControl>;
type Button = Retained<NSButton>;
type Page = Retained<NSView>;
const KEYS: [&str;8] = ["G4","G5","G6","G7","G8","G9","G10","G11"];
const TYPES: [&str;5] = ["单击","DPI","G-Shift","按住","长按"];
pub(crate) static SLOTS: Mutex<Option<Result<(u8,Vec<(u8,bool)>),String>>> = Mutex::new(None);

struct Builder<'a> {
    mtm: MainThreadMarker,
    target: &'a PanelDispatcher,
    view: Page,
    height: f64,
}

impl<'a> Builder<'a> {
    unsafe fn new(mtm: MainThreadMarker, target: &'a PanelDispatcher, stack: &NSStackView) -> Self {
        let view = NSView::new(mtm);
        view.widthAnchor().constraintEqualToConstant(740.0).setActive(true);
        view.heightAnchor().constraintEqualToConstant(280.0).setActive(true);
        view.setHidden(true);
        stack.addArrangedSubview(&view);
        Self { mtm,target,view,height:280. }
    }
    unsafe fn inspector(mtm: MainThreadMarker, target: &'a PanelDispatcher, parent: &NSView) -> Self {
        let w = openlogi::INSPECTOR;
        let h = openlogi::BODY;
        let view = NSView::initWithFrame(mtm.alloc(),openlogi::frame(PopoverPanel::PANEL_WIDTH-w,0.,w,h));
        let bg = NSBox::new(mtm);
        bg.setBoxType(NSBoxType::NSBoxCustom);
        bg.setBorderWidth(0.);
        bg.setFillColor(&openlogi::surface());
        bg.setFrame(view.bounds());
        view.addSubview(&bg);
        let edge = NSBox::new(mtm);
        edge.setBoxType(NSBoxType::NSBoxCustom);
        edge.setBorderWidth(0.);
        edge.setFillColor(&openlogi::line());
        edge.setFrame(openlogi::frame(0.,0.,1.,h));
        view.addSubview(&edge);
        view.setHidden(true);
        parent.addSubview(&view);
        Self { mtm,target,view,height:h }
    }
    fn rect(&self,x:f64, top:f64, w:f64, h:f64) -> NSRect {
        openlogi::frame(x,self.height-top-h,w,h)
    }
    unsafe fn label(&self, x:f64,y:f64,w:f64,title:&str, strong:bool) -> Field {
        let f = NSTextField::labelWithString(&NSString::from_str(title),self.mtm);
        f.setFrame(self.rect(x,y,w,22.0));
        if strong {
            f.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
            f.setTextColor(Some(&PopoverPanel::color_primary_text()));
        } else {
            f.setFont(Some(&NSFont::systemFontOfSize(12.0)));
            f.setTextColor(Some(&PopoverPanel::color_secondary_text()));
        }
        self.view.addSubview(&f);
        f
    }
    unsafe fn input(&self,x:f64,y:f64,w:f64,hint:&str) -> Field {
        let f = NSTextField::new(self.mtm);
        f.setBezeled(true);
        f.setEditable(true);
        f.setSelectable(true);
        f.setFont(Some(&NSFont::systemFontOfSize(13.0)));
        f.setPlaceholderString(Some(&NSString::from_str(hint)));
        f.setFrame(self.rect(x,y,w,25.0));
        self.view.addSubview(&f);
        f
    }
    unsafe fn button(&self,x:f64,y:f64,w:f64,title:&str,tag:isize) -> Button {
        let b = NSButton::buttonWithTitle_target_action(&NSString::from_str(title),
            Some(self.target),Some(sel!(editSettings:)),self.mtm);
        b.setTag(tag);
        b.setFrame(self.rect(x,y,w,32.0));
        self.view.addSubview(&b);
        b
    }
    unsafe fn segments(&self,x:f64,y:f64,w:f64,labels:&[&str],tag:isize) -> Segments {
        let names = NSArray::from_vec(labels.iter().map(|s| NSString::from_str(s)).collect());
        let s = NSSegmentedControl::segmentedControlWithLabels_trackingMode_target_action(
            &names,NSSegmentSwitchTracking::SelectOne,Some(self.target),Some(sel!(editSettings:)),self.mtm);
        s.setTag(tag);
        s.setFrame(self.rect(x,y,w,30.0));
        for (i, label) in labels.iter().enumerate() {
            // Reserve room for G10/G11 without changing the order of the hardware keys.
            let width = if tag == 12 {
                if label.len() == 3 { 45.0 } else { 32.0 }
            } else {
                (w - 14.0) / labels.len() as f64
            };
            let _: () = msg_send![&*s, setWidth: width, forSegment: i as isize];
        }
        s.setSelectedSegment(0);
        self.view.addSubview(&s);
        s
    }
    unsafe fn divider(&self,y:f64) {
        let line = PopoverPanel::create_separator(self.mtm,740.0);
        line.setFrame(self.rect(0.0,y,740.0,1.0));
        self.view.addSubview(&line);
    }
}

pub(super) struct Inspector {
    pages: [Page;3],
    key: Segments, kind: Segments, normal: Field, argument: Field, duration: Field,
    shifted: Field, help: Field, capture: Button, engine: Button, save: Button,
    key_note: Field, app_note: Field, selected: Cell<usize>,
    bundle: Field, name: Field, dpi: Field, hz: Field, app_key: Segments, combo: Field,
    slot_note: Field, slots: Vec<Button>, mode: Button, board: Cell<bool>,
}

fn text(f:&NSTextField) -> String { unsafe { f.stringValue().to_string().trim().to_owned() } }
fn put(f:&NSTextField,s:&str) { unsafe { f.setStringValue(&NSString::from_str(s)); } }
fn note(f:&NSTextField,s:&str,error:bool) {
    put(f,s);
    let color = if error { PopoverPanel::color_warning_orange() } else { PopoverPanel::color_accent() };
    unsafe { f.setTextColor(Some(&color)); }
}

impl Inspector {
    pub(super) unsafe fn new(mtm:MainThreadMarker,target:&PanelDispatcher,workspace:&openlogi::Workspace) -> Self {
        let stack = &workspace.stack;
        let a = Builder::inspector(mtm,target,&workspace.detail);
        let key_note = a.label(16.,19.,296.,"按键",true);
        let key = a.segments(16.,50.,296.,&KEYS,12);
        a.label(16.,96.,296.,"触发方式",false);
        let kind = a.segments(16.,118.,296.,&TYPES,13);
        let help = a.label(16.,158.,296.,"",false);
        help.setFrame(a.rect(16.,158.,296.,51.));
        let _: () = msg_send![&*help, setMaximumNumberOfLines: 3isize];
        let _: () = msg_send![&*help, setLineBreakMode: 0usize];
        a.label(16.,220.,100.,"单击快捷键",false);
        let normal = a.input(114.,215.,198.,"例如 cmd+c");
        a.label(16.,261.,100.,"G-Shift 层",false);
        let shifted = a.input(114.,256.,198.,"例如 cmd+v");
        a.label(16.,302.,100.,"动作参数",false);
        let argument = a.input(114.,297.,198.,"快捷键或 DPI");
        a.label(16.,343.,100.,"长按时间",false);
        let duration = a.input(114.,338.,140.,"600");
        a.label(266.,343.,46.,"毫秒",false);
        a.button(13.,383.,145.,"撤销编辑",14);
        let save = a.button(164.,383.,151.,"保存动作",15);
        let line = PopoverPanel::create_separator(mtm,296.);
        line.setFrame(a.rect(16.,440.,296.,1.));
        a.view.addSubview(&line);
        a.label(16.,460.,296.,"按键控制",true);
        let engine = a.button(13.,489.,302.,"启用宏引擎",10);
        let capture = a.button(13.,528.,302.,"启用原生重映射",11);

        let p = Builder::new(mtm,target,stack);
        p.label(0.,6.,280.,"按应用切换",true);
        p.button(352.,0.,120.,"最近应用",20);
        p.button(472.,0.,100.,"上一项",21);
        p.button(572.,0.,100.,"下一项",22);
        p.button(672.,0.,68.,"新增",23);
        p.label(0.,50.,94.,"应用 ID",false);
        let bundle = p.input(96.,45.,310.,"com.googlecode.iterm2");
        p.label(432.,50.,80.,"配置名称",false);
        let name = p.input(514.,45.,223.,"例如 终端");
        p.label(0.,88.,94.,"指针 DPI",false);
        let dpi = p.input(96.,83.,127.,"跟随全局");
        p.label(244.,88.,100.,"报告率 (Hz)",false);
        let hz = p.input(350.,83.,113.,"跟随全局");
        p.label(482.,88.,258.,"125  /  250  /  500  /  1000",false);
        p.divider(123.);
        p.label(0.,142.,96.,"单击覆盖",false);
        let app_key = p.segments(96.,134.,644.,&KEYS,24);
        let combo = p.input(96.,173.,240.,"留空继承全局单击");
        p.label(352.,178.,385.,"每次保存一个按键。应用配置独立于全局设置。",false);
        p.label(0.,209.,736.,"应用切到前台时生效。移除关联后保留配置档。",false);
        p.divider(233.);
        let app_note = p.label(0.,249.,495.,"",false);
        p.button(498.,240.,122.,"移除关联",25);
        p.button(620.,240.,120.,"保存配置",26);

        let o = Builder::new(mtm,target,stack);
        o.label(0.,6.,300.,"鼠标板载内存",true);
        let mode = o.button(548.,0.,192.,"切换到板载模式",30);
        o.label(0.,44.,732.,"主机模式使用 G502Hub 的按键与灯效。板载模式由鼠标执行已保存的配置。",false);
        o.divider(83.);
        o.label(0.,102.,460.,"选择已启用的配置档",true);
        let slots = (1..=5).map(|i| {
            let b = o.button((i-1) as f64 * 149.,139.,144.,&format!("配置 {i}"),30+i);
            b.setEnabled(false);
            b
        }).collect();
        o.label(0.,193.,732.,"切换前会检查槽位状态。此处只选择配置，不会覆盖鼠标中的宏或配置内容。",false);
        o.divider(233.);
        let slot_note = o.label(0.,249.,584.,"连接设备后读取板载目录",false);
        o.button(606.,240.,134.,"重新读取",36);

        Self { pages:[a.view,p.view,o.view], key,kind,normal,argument,duration,shifted,
            help,capture,engine,save,key_note,app_note,selected:Cell::new(0),
            bundle,name,dpi,hz,app_key,combo,slot_note,slots,mode,board:Cell::new(false) }
    }

    unsafe fn describe(&self) {
        let kind = self.kind.selectedSegment();
        self.argument.setEnabled(matches!(kind,1|3|4));
        self.duration.setEnabled(kind==4);
        self.normal.setEnabled(matches!(kind,0|4));
        self.shifted.setEnabled(kind!=2);
        let hint = match kind {
            1 => "DPI Shift 按住生效，松开恢复。输入 100–25600，步进 50。",
            2 => "按住此键，再按另一个键执行它的 G-Shift 层动作。",
            3 => "按下和松开时同步发送快捷键，例如 space 或 ctrl+shift+m。",
            4 => "短按执行普通单击，长按执行动作参数中的快捷键。阈值为 150–5000 毫秒。",
            _ => "单击和 G-Shift 层可分别设置快捷键。录制序列或输入文字请前往「宏与文字」。",
        };
        put(&self.help,hint);
    }

    unsafe fn load_key(&self, c:&Config, i:usize) {
        let Some(k) = G_KEYS.get(i) else { return };
        self.selected.set(i);
        self.key.setSelectedSegment(i as isize);
        let rule = c.buttons.get(k.id).cloned().unwrap_or_default();
        let base = c.macros.get(k.id);
        let normal = base.map_or(Some(String::new()), |b| if b.enabled {settings::simple(&b.actions)} else {None});
        self.normal.setEditable(normal.is_some());
        put(&self.normal,&normal.unwrap_or_else(|| "已保留宏与文字设置".into()));
        let mut complex = false;
        let mut read = |actions:&[crate::config::Action]| settings::simple(actions)
            .unwrap_or_else(|| { complex=true; "多步动作".into() });
        let (kind, arg) = if let Some(v) = rule.dpi_shift { (1,v.to_string()) }
            else if rule.g_shift { (2,String::new()) }
            else if let Some(keys) = rule.hold_keys { (3,keys) }
            else if !rule.long_press.is_empty() { (4,read(&rule.long_press)) }
            else { (0,String::new()) };
        self.kind.setSelectedSegment(kind);
        put(&self.argument,&arg);
        put(&self.duration,&if rule.long_ms==0 { "600".into() } else {rule.long_ms.to_string()});
        put(&self.shifted,&read(&rule.shifted));
        self.save.setEnabled(!complex);
        self.describe();
        let label = if complex { "多步动作受保护，请在配置文件中编辑".to_string() }
            else { format!("{}   ·   {}",k.name,k.desc) };
        note(&self.key_note,&label,complex);
    }

    unsafe fn load_combo(&self,c:&Config) {
        let Some(k) = G_KEYS.get(self.app_key.selectedSegment() as usize) else {return};
        let combo = c.profiles.get(&text(&self.name)).and_then(|p| p.macros.get(k.id))
            .map_or(Some(String::new()),|m| if m.enabled {settings::simple(&m.actions)} else {None});
        self.combo.setEditable(combo.is_some());
        put(&self.combo,&combo.unwrap_or_else(|| "已保留多步动作".into()));
    }

    unsafe fn load_app(&self,c:&Config,bundle:&str) {
        put(&self.bundle,bundle);
        let name = c.applications.get(bundle).cloned().unwrap_or_default();
        put(&self.name,&name);
        let p = c.profiles.get(&name);
        put(&self.dpi,&p.and_then(|p|p.active_dpi).map(|v|v.to_string()).unwrap_or_default());
        put(&self.hz,&p.and_then(|p|p.rate_hz).map(|v|v.to_string()).unwrap_or_default());
        self.load_combo(c);
        note(&self.app_note,&format!("已关联 {} 个应用",c.applications.len()),false);
    }

    pub(super) unsafe fn show(&self, tab:usize) {
        for (i,p) in self.pages.iter().enumerate() { p.setHidden(tab != i+3); }
        if tab == 5 { dispatch_menu_action("slots:read"); }
        if let Ok(c) = config::load() {
            if tab == 3 {
                self.load_key(&c,self.selected.get());
                PopoverPanel::select_gkey(G_KEYS[self.selected.get()].id,false);
            }
            if tab == 4 && text(&self.bundle).is_empty() {
                self.load_app(&c,c.applications.keys().next().map(String::as_str).unwrap_or(""));
            }
        }
    }

    pub(super) unsafe fn select(&self,tab:usize,id:&str) {
        let Some(i) = G_KEYS.iter().position(|k| k.id == id) else {return};
        if let Ok(c) = config::load() {
            if tab == 3 { self.load_key(&c,i); }
            else if tab == 4 {
                self.app_key.setSelectedSegment(i as isize);
                self.load_combo(&c);
            }
        }
    }

    unsafe fn action(&self, tag:isize) -> Result<()> {
        let c = config::load()?;
        match tag {
            10 => { dispatch_menu_action("macro:toggle"); }
            11 => { dispatch_menu_action("macro:capture"); }
            12 | 24 => {
                let ctrl = if tag == 12 { &self.key } else { &self.app_key };
                if let Some(k) = G_KEYS.get(ctrl.selectedSegment() as usize) {
                    self.select(if tag == 12 {3} else {4},k.id);
                    PopoverPanel::select_gkey(k.id,false);
                }
            }
            13 => {
                if self.kind.selectedSegment()==2 { put(&self.shifted,""); }
                self.describe();
            }
            14 => self.load_key(&c,self.selected.get()),
            15 => {
                let id = G_KEYS[self.selected.get()].id;
                let kind = self.kind.selectedSegment();
                let rule = settings::rule(kind,&text(&self.argument),&text(&self.duration),&text(&self.shifted))?;
                let normal = (self.normal.isEditable() && matches!(kind,0|4)).then(|| text(&self.normal));
                config::update(|cfg| settings::save_key(cfg,id,rule,normal.as_deref()))??;
                dispatch_menu_action("macro:rules");
                note(&self.key_note,if c.hardware_capture && crate::macro_engine::is_tap_running() {
                    "动作已保存，等待设备同步"
                } else { "已保存。高级动作需启用宏引擎和原生重映射" },false);
            }
            20 => {
                let bundle = crate::applications::recent();
                ensure!(!bundle.is_empty(),"请先切换到目标应用，再返回此处");
                self.load_app(&c,&bundle);
            }
            21 | 22 => {
                let list:Vec<_> = c.applications.keys().collect();
                ensure!(!list.is_empty(),"暂无关联，请新建配置");
                let current = text(&self.bundle);
                let idx = list.iter().position(|b| **b==current).map_or(0, |i|
                    (i + if tag==21 {list.len()-1} else {1}) % list.len());
                self.load_app(&c,list[idx]);
            }
            23 => self.load_app(&c,""),
            25 => {
                let id = text(&self.bundle);
                ensure!(c.applications.contains_key(&id),"该应用尚未关联");
                config::update(|cfg| {cfg.applications.remove(&id);})?;
                self.load_app(&config::load()?,"");
                note(&self.app_note,"关联已移除，配置档已保留",false);
                dispatch_menu_action("macro:rules");
            }
            26 => {
                let k = &G_KEYS[self.app_key.selectedSegment() as usize];
                let combo = self.combo.isEditable().then(|| text(&self.combo));
                let name = text(&self.name);
                let bundle = text(&self.bundle);
                if c.profiles.contains_key(&name) && c.applications.get(&bundle) != Some(&name) {
                    ensure!(!c.applications.values().any(|v| v == &name), "名称已在使用，请为新应用输入其他名称");
                    ensure!(!bundle.is_empty() && bundle.contains('.') && !bundle.chars().any(char::is_whitespace)
                        && !bundle.contains(':'), "请填写应用的 Bundle ID");
                    config::update(|cfg| { cfg.applications.insert(bundle.clone(),name.clone()); })?;
                    self.load_app(&config::load()?,&bundle);
                    dispatch_menu_action("macro:rules");
                    note(&self.app_note,"已重新关联已有配置，保留原参数。修改后请再次保存。",false);
                    return Ok(());
                }
                let dpi = text(&self.dpi);
                let hz = text(&self.hz);
                config::update(|cfg| settings::save_app(cfg,&bundle,&name,&dpi,&hz,k.id,combo.as_deref()))??;
                dispatch_menu_action("macro:rules");
                note(&self.app_note,"已保存，切换到目标应用时生效",false);
            }
            30 => {
                dispatch_menu_action("mode:toggle");
                dispatch_menu_action("slots:read");
            }
            31..=36 => {
                if tag!=36 { ensure!(self.board.get(),"请先切换至板载模式"); }
                for b in &self.slots { b.setEnabled(false); }
                note(&self.slot_note,"正在读取鼠标…",false);
                let arg = if tag==36 {"read".into()} else {(tag-30).to_string()};
                dispatch_menu_action(&format!("slots:{arg}"));
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) unsafe fn status(&self, connected:bool,mode:&str) {
        let recording = !matches!(crate::macro_engine::recording_phase(),crate::macro_engine::RecordingPhase::Idle);
        self.engine.setEnabled(!recording);
        self.capture.setEnabled(!recording);
        let enabled = config::load().is_ok_and(|c| c.hardware_capture);
        let active = crate::features::mouse_button_spy::capture::active();
        self.capture.setTitle(&NSString::from_str(if active {"关闭原生重映射"}
            else if enabled {"重映射待生效 · 关闭"} else {"启用原生重映射"}));
        self.engine.setTitle(&NSString::from_str(if crate::macro_engine::is_tap_running() {
            "停用宏引擎" } else {"启用宏引擎"}));
        self.board.set(mode=="板载控制");
        self.mode.setEnabled(connected && mode!="未知");
        self.mode.setTitle(&NSString::from_str(if self.board.get() {"切换到主机模式"} else {"切换到板载模式"}));
        for b in &self.slots { b.setEnabled(false); }
        if !connected {
            for (i,b) in self.slots.iter().enumerate() {
                b.setTitle(&NSString::from_str(&format!("配置 {}",i+1)));
            }
            note(&self.slot_note,"未连接鼠标",true);
            if let Ok(mut slots) = SLOTS.lock() { *slots=None; }
            return;
        }
        if let Ok(result) = SLOTS.lock() {
            match result.as_ref() {
                Some(Ok((active,entries))) => {
                    for (i,b) in self.slots.iter().enumerate() {
                        let n = (i+1) as u8;
                        let enabled = entries.contains(&(n,true));
                        let title = if n == *active {format!("✓  配置 {n}")}
                            else if enabled {format!("配置 {n}")} else {format!("{n}  ·  未启用")};
                        b.setTitle(&NSString::from_str(&title));
                        b.setEnabled(self.board.get() && enabled && n!=*active);
                    }
                    note(&self.slot_note,if self.board.get() {"点选可用槽位即可切换"} else {"切到板载模式后可选择槽位"},false);
                }
                Some(Err(_)) => note(&self.slot_note,"未能读取或切换槽位，请唤醒鼠标后重试",true),
                None => note(&self.slot_note,"等待目录数据",false),
            }
        }
    }
}

pub(super) fn dispatch(tag:isize) {
    HOLDER.with(|cell| {
        if let Some(h) = cell.borrow().as_ref() {
            unsafe {
                h.panel.makeFirstResponder(None);
                if let Err(e) = h.inspector.action(tag) {
                    let f = match tag { 20..=29 => &h.inspector.app_note, 30..=36 => &h.inspector.slot_note,
                        _ => &h.inspector.key_note };
                    note(f,&e.to_string(),true);
                }
            }
        }
    });
}

pub(super) fn labels(c:&Config) -> std::collections::HashMap<String,String> {
    G_KEYS.iter().filter_map(|k| {
        let special = c.buttons.get(k.id).filter(|r| r.usable() && c.hardware_capture);
        let binding = c.macros.get(k.id).filter(|b| b.enabled && !b.actions.is_empty());
        let title = match special {
            Some(r) if r.g_shift => "G-Shift".into(),
            Some(r) if r.dpi_shift.is_some() => "DPI Shift".into(),
            Some(r) if r.hold_keys.is_some() => "按住快捷键".into(),
            Some(r) if !r.long_press.is_empty() => "单击 / 长按".into(),
            Some(r) if !r.shifted.is_empty() => "双层动作".into(),
            _ => {
                let b = binding?;
                let a = &b.actions[0];
                if b.actions.len()>1 { "按键序列".into() }
                else if a.device_action.is_some() { "显示电量".into() }
                else if a.text.is_some() { "输入文字".into() }
                else if let Some(keys) = &a.keys {
                    let s = keys.replace("cmd+","⌘").replace("ctrl+","⌃").replace("shift+","⇧")
                        .replace("alt+","⌥").replace("bracket_left","[").replace("bracket_right","]");
                    if s.chars().count()<=7 {s.to_uppercase()} else {"快捷键".into()}
                } else { "自定义".into() }
            }
        };
        Some((k.name.to_owned(),title))
    }).collect()
}
