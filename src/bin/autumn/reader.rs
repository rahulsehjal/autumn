//! What people hear who do not see the windows of Autumn. Screen readers ask on
//! threads of their own, so they get a copy of what is on show, and what they
//! want to have pressed comes to the window as a message. The fields are not in
//! it: Windows tells about its own ones, which take what is typed, and it never
//! gives a key away.
#![allow(non_upper_case_globals)] // the names of Windows
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU32, Ordering, fence};
use std::sync::{Arc, Mutex, MutexGuard};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, SAFEARRAY};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{CHILDID_SELF, GetWindowRect, OBJID_CLIENT, PostMessageW, WM_APP};
use windows::core::{BOOL, BSTR, ComObject, ComObjectInner, Error, GUID, HRESULT, IUnknown, IUnknownImpl, Interface, PCWSTR, Result};
use wingman::board::{Act, Item, Role};

/// Somebody wants the thing with this number to be pressed.
pub const WM_PRESS: u32 = WM_APP + 30;

struct Node {
    /// It stays the same for as long as the thing is there.
    id: i32,
    name: String,
    /// What it is for, or what is written beside it.
    note: String,
    role: Role,
    area: RECT,
    act: Option<Act>,
    on: bool,
    here: bool,
    /// It is in a list, and has been moved out of sight.
    hidden: bool,
}

struct Shared {
    hwnd: isize,
    nodes: Mutex<Vec<Node>>,
}

impl Shared {
    fn nodes(&self) -> MutexGuard<'_, Vec<Node>> {
        self.nodes.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Belongs to a window, and knows what is on it once somebody has asked.
pub struct Reader {
    shared: Arc<Shared>,
    asked: bool,
}

impl Reader {
    pub fn new(hwnd: HWND) -> Self {
        Self { shared: Arc::new(Shared { hwnd: hwnd.0 as isize, nodes: Mutex::default() }), asked: false }
    }

    /// Somebody wants to know what there is. Give this to `answer` once there is
    /// something, and nothing is borrowed.
    pub fn ask(&mut self) -> IRawElementProviderSimple {
        self.asked = true;
        Part::of(&self.shared, None)
    }

    /// What `say` needs, if anybody listens.
    pub fn window(&self) -> Option<IRawElementProviderSimple> {
        self.asked.then(|| Part::of(&self.shared, None))
    }

    /// Nobody has asked yet, so `show` would be for nothing.
    pub fn sleeps(&self) -> bool {
        !self.asked
    }

    /// These things are on show now. `spot` says where something is in the
    /// picture, whose corner is at `at` on the screen. Returns what a screen
    /// reader should be told once nothing is borrowed.
    pub fn show(&self, items: &[Item], focus: Option<&Act>, at: POINT, spot: impl Fn(&Item) -> ((i32, i32, i32, i32), bool)) -> Option<IRawElementProviderSimple> {
        let mut nodes: Vec<Node> = Vec::new();
        for i in items {
            let Some(role) = i.role().filter(|r| *r != Role::Field) else { continue };
            let mut hash = DefaultHasher::new();
            i.act.as_ref().map_or_else(|| i.name.clone(), |a| format!("{a:?}")).hash(&mut hash);
            let mut id = hash.finish() as i32;
            // The same words may be there twice.
            while nodes.iter().any(|n| n.id == id) {
                id = id.wrapping_add(1);
            }
            let ((left, top, right, bottom), seen) = spot(i);
            let area = RECT { left: at.x + left, top: at.y + top, right: at.x + right, bottom: at.y + bottom };
            let here = i.act.is_some() && i.act.as_ref() == focus;
            nodes.push(Node { id, name: i.name.clone(), note: i.note().into(), role, area, act: i.act.clone(), on: i.on, here, hidden: !seen });
        }
        let old = std::mem::replace(&mut *self.shared.nodes(), nodes);
        let here = |all: &[Node]| all.iter().find(|n| n.here).map(|n| n.id);
        let new = here(&self.shared.nodes());
        new.filter(|_| new != here(&old)).map(|id| Part::of(&self.shared, Some(id)))
    }

    /// What `WM_PRESS` with this number means.
    pub fn act(&self, id: WPARAM) -> Option<Act> {
        self.shared.nodes().iter().find(|n| n.id == id.0 as i32)?.act.clone()
    }
}

/// This `WM_GETOBJECT` is a question for a `Reader`.
pub fn is_asked(lp: LPARAM) -> bool {
    lp.0 as i32 == UiaRootObjectId
}

pub fn answer(hwnd: HWND, wp: WPARAM, lp: LPARAM, root: &IRawElementProviderSimple) -> LRESULT {
    unsafe { UiaReturnRawElementProvider(hwnd, wp, lp, root) }
}

/// The window is gone, and so is everything on it.
pub fn leave(hwnd: HWND) {
    unsafe { UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None) };
}

/// What screen readers call a window of Windows, as a field that is painted by
/// somebody else. None is for the end of the window.
pub fn call(hwnd: HWND, name: Option<PCWSTR>) {
    let object = OBJID_CLIENT.0 as u32;
    unsafe {
        // Without it, the field has no name. Nobody has to know why.
        let Ok(names) = CoCreateInstance::<_, IAccPropServices>(&CAccPropServices, None, CLSCTX_INPROC_SERVER) else { return };
        let _ = match name {
            Some(n) => names.SetHwndPropStr(hwnd, object, CHILDID_SELF, PROPID_ACC_NAME, n),
            None => names.ClearHwndProps(hwnd, object, CHILDID_SELF, &[PROPID_ACC_NAME]),
        };
    }
}

/// Something has happened without the user, who should hear of it.
pub fn say(window: Option<IRawElementProviderSimple>, text: &str) {
    if let Some(w) = window {
        let _ = unsafe { UiaRaiseNotificationEvent(&w, NotificationKind_ActionCompleted, NotificationProcessing_ImportantMostRecent, &BSTR::from(text), &BSTR::from("news")) };
    }
}

/// The keyboard is somewhere else.
pub fn tell(part: Option<IRawElementProviderSimple>) {
    if let Some(p) = part {
        let _ = unsafe { UiaRaiseAutomationEvent(&p, UIA_AutomationFocusChangedEventId) };
    }
}

/// There is nothing. That is not an error, and Windows expects it in this way.
fn nothing<T>() -> Result<T> {
    Err(Error::empty())
}

fn failed<T>(code: u32) -> Result<T> {
    Err(Error::from(HRESULT(code as i32)))
}

fn rect(r: &RECT) -> UiaRect {
    UiaRect { left: r.left as f64, top: r.top as f64, width: (r.right - r.left) as f64, height: (r.bottom - r.top) as f64 }
}

/// The window, or one thing on it. The macro of the `windows` crate for this
/// writes code that needs `windows_core` as a crate of its own, so the usual
/// way is gone here on foot: a pointer for each interface, in this order, and
/// the count of those who hold it.
#[repr(C)]
struct Part {
    simple: &'static IRawElementProviderSimple_Vtbl,
    fragment: &'static IRawElementProviderFragment_Vtbl,
    root: &'static IRawElementProviderFragmentRoot_Vtbl,
    invoke: &'static IInvokeProvider_Vtbl,
    toggle: &'static IToggleProvider_Vtbl,
    choice: &'static ISelectionItemProvider_Vtbl,
    count: AtomicU32,
    shared: Arc<Shared>,
    /// None is the window itself.
    id: Option<i32>,
}

impl Part {
    fn of(shared: &Arc<Shared>, id: Option<i32>) -> IRawElementProviderSimple {
        // The number says how many pointers before it the object begins.
        let part = Box::new(Part {
            simple: const { &IRawElementProviderSimple_Vtbl::new::<Part, 0>() },
            fragment: const { &IRawElementProviderFragment_Vtbl::new::<Part, -1>() },
            root: const { &IRawElementProviderFragmentRoot_Vtbl::new::<Part, -2>() },
            invoke: const { &IInvokeProvider_Vtbl::new::<Part, -3>() },
            toggle: const { &IToggleProvider_Vtbl::new::<Part, -4>() },
            choice: const { &ISelectionItemProvider_Vtbl::new::<Part, -5>() },
            count: AtomicU32::new(1),
            shared: shared.clone(),
            id,
        });
        unsafe { IRawElementProviderSimple::from_raw(Box::into_raw(part).cast()) }
    }

    fn other(&self, n: Option<&Node>) -> Result<IRawElementProviderFragment> {
        n.map_or_else(nothing, |n| Part::of(&self.shared, Some(n.id)).cast())
    }

    fn window(&self) -> HWND {
        HWND(self.shared.hwnd as *mut _)
    }

    fn node<R>(&self, f: impl FnOnce(&Node) -> R) -> Result<R> {
        match self.shared.nodes().iter().find(|n| Some(n.id) == self.id) {
            Some(n) => Ok(f(n)),
            None => failed(UIA_E_ELEMENTNOTAVAILABLE),
        }
    }

    fn press(&self) -> Result<()> {
        // Something that does nothing now is still there, but grey.
        if self.node(|n| n.act.is_none())? {
            return failed(UIA_E_ELEMENTNOTENABLED);
        }
        unsafe { PostMessageW(Some(self.window()), WM_PRESS, WPARAM(self.id.unwrap_or(0) as usize), LPARAM(0)) }
    }
}

impl IUnknownImpl for Part {
    type Impl = Self;
    type Identity = IRawElementProviderSimple;

    fn get_impl(&self) -> &Self {
        self
    }

    fn get_impl_mut(&mut self) -> &mut Self {
        self
    }

    fn into_inner(self) -> Self {
        self
    }

    unsafe fn QueryInterface(&self, iid: *const GUID, to: *mut *mut c_void) -> HRESULT {
        if iid.is_null() || to.is_null() {
            return E_POINTER;
        }
        let iid = unsafe { *iid };
        let at: *const c_void = if iid == IUnknown::IID || iid == IRawElementProviderSimple::IID {
            (&raw const self.simple).cast()
        } else if iid == IRawElementProviderFragment::IID {
            (&raw const self.fragment).cast()
        } else if iid == IRawElementProviderFragmentRoot::IID && self.id.is_none() {
            (&raw const self.root).cast()
        } else if iid == IInvokeProvider::IID {
            (&raw const self.invoke).cast()
        } else if iid == IToggleProvider::IID {
            (&raw const self.toggle).cast()
        } else if iid == ISelectionItemProvider::IID {
            (&raw const self.choice).cast()
        } else {
            unsafe { *to = std::ptr::null_mut() };
            return E_NOINTERFACE;
        };
        self.AddRef();
        unsafe { *to = at.cast_mut() };
        S_OK
    }

    fn AddRef(&self) -> u32 {
        self.count.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe fn Release(this: *mut Self) -> u32 {
        let left = unsafe { &(*this).count }.fetch_sub(1, Ordering::Release) - 1;
        if left == 0 {
            fence(Ordering::Acquire);
            drop(unsafe { Box::from_raw(this) });
        }
        left
    }

    fn is_reference_count_one(&self) -> bool {
        self.count.load(Ordering::Acquire) == 1
    }

    unsafe fn GetTrustLevel(&self, _: *mut i32) -> HRESULT {
        E_NOTIMPL
    }

    fn to_object(&self) -> ComObject<Self> {
        self.AddRef();
        unsafe { ComObject::from_raw(NonNull::from(self)) }
    }
}

impl ComObjectInner for Part {
    type Outer = Self;

    fn into_object(self) -> ComObject<Self> {
        unsafe { ComObject::from_raw(NonNull::from(Box::leak(Box::new(self)))) }
    }
}

impl IRawElementProviderSimple_Impl for Part {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }

    fn GetPatternProvider(&self, what: UIA_PATTERN_ID) -> Result<IUnknown> {
        if self.id.is_none() {
            return nothing();
        }
        let can = matches!(
            (what, self.node(|n| n.role)?),
            (UIA_InvokePatternId, Role::Button | Role::Link | Role::Entry)
                | (UIA_TogglePatternId, Role::Switch)
                | (UIA_SelectionItemPatternId, Role::Tab | Role::Choice)
        );
        if can { Part::of(&self.shared, self.id).cast() } else { nothing() }
    }

    fn GetPropertyValue(&self, what: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if self.id.is_none() {
            // Windows knows the rest, as the title.
            return Ok(if what == UIA_ControlTypePropertyId { VARIANT::from(UIA_WindowControlTypeId.0) } else { VARIANT::default() });
        }
        self.node(|n| match what {
            UIA_NamePropertyId => VARIANT::from(BSTR::from(&n.name)),
            UIA_HelpTextPropertyId if !n.note.is_empty() => VARIANT::from(BSTR::from(&n.note)),
            UIA_ControlTypePropertyId => VARIANT::from(match n.role {
                Role::Text => UIA_TextControlTypeId.0,
                Role::Picture => UIA_ImageControlTypeId.0,
                Role::Button | Role::Switch => UIA_ButtonControlTypeId.0,
                Role::Link => UIA_HyperlinkControlTypeId.0,
                Role::Tab => UIA_TabItemControlTypeId.0,
                Role::Choice => UIA_RadioButtonControlTypeId.0,
                Role::Entry => UIA_MenuItemControlTypeId.0,
                Role::Field => UIA_EditControlTypeId.0,
            }),
            UIA_IsKeyboardFocusablePropertyId => VARIANT::from(n.act.is_some()),
            UIA_HasKeyboardFocusPropertyId => VARIANT::from(n.here),
            UIA_IsEnabledPropertyId => VARIANT::from(n.act.is_some() || matches!(n.role, Role::Text | Role::Picture)),
            UIA_IsOffscreenPropertyId => VARIANT::from(n.hidden),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if self.id.is_none() { unsafe { UiaHostProviderFromHwnd(self.window()) } } else { nothing() }
    }
}

impl IRawElementProviderFragment_Impl for Part {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let nodes = self.shared.nodes();
        let Some(id) = self.id else {
            return match to {
                NavigateDirection_FirstChild => self.other(nodes.first()),
                NavigateDirection_LastChild => self.other(nodes.last()),
                _ => nothing(), // Windows knows what is around the window
            };
        };
        let Some(i) = nodes.iter().position(|n| n.id == id) else { return failed(UIA_E_ELEMENTNOTAVAILABLE) };
        match to {
            NavigateDirection_Parent => Part::of(&self.shared, None).cast(),
            NavigateDirection_NextSibling => self.other(nodes.get(i + 1)),
            NavigateDirection_PreviousSibling => self.other(i.checked_sub(1).and_then(|i| nodes.get(i))),
            _ => nothing(),
        }
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        let Some(id) = self.id else { return nothing() };
        unsafe {
            let all = SafeArrayCreateVector(VT_I4, 0, 2);
            if all.is_null() {
                return Err(Error::from(E_OUTOFMEMORY));
            }
            for (i, v) in [UiaAppendRuntimeId as i32, id].iter().enumerate() {
                SafeArrayPutElement(all, &(i as i32), (&raw const *v).cast())?;
            }
            Ok(all)
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        if self.id.is_some() {
            return self.node(|n| rect(&n.area));
        }
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.window(), &mut r)? };
        Ok(rect(&r))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        nothing()
    }

    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Part::of(&self.shared, None).cast()
    }
}

impl IRawElementProviderFragmentRoot_Impl for Part {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let has = |r: &RECT| x >= r.left as f64 && x < r.right as f64 && y >= r.top as f64 && y < r.bottom as f64;
        self.other(self.shared.nodes().iter().rev().find(|n| !n.hidden && has(&n.area)))
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        self.other(self.shared.nodes().iter().find(|n| n.here))
    }
}

impl IInvokeProvider_Impl for Part {
    fn Invoke(&self) -> Result<()> {
        self.press()
    }
}

impl IToggleProvider_Impl for Part {
    fn Toggle(&self) -> Result<()> {
        self.press()
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        self.node(|n| if n.on { ToggleState_On } else { ToggleState_Off })
    }
}

impl ISelectionItemProvider_Impl for Part {
    fn Select(&self) -> Result<()> {
        self.press()
    }

    fn AddToSelection(&self) -> Result<()> {
        self.press()
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        Err(Error::from(E_NOTIMPL)) // one of them is always chosen
    }

    fn IsSelected(&self) -> Result<BOOL> {
        self.node(|n| n.on.into())
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        nothing()
    }
}
