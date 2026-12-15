#![cfg(all(
    target_os = "linux",
    target_arch = "x86_64",
    feature = "trigger-editor"
))]
mod common;
use common::{message, runloop, *};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use vst3::{
    Class, ComPtr, ComWrapper,
    Steinberg::{Vst::*, *},
};

struct Host {
    processor: Rc<ComPtr<IConnectionPoint>>,
    frames: Rc<RefCell<Vec<Value>>>,
    faults: Rc<Faults>,
}
#[derive(Default)]
struct Faults {
    defer_confirm: Cell<bool>,
    refuse_reply: Cell<bool>,
    defer_retired_ack: Cell<bool>,
    reenter_offer: Cell<Option<u64>>,
    defer_automation_ack: Cell<bool>,
    refuse_projection: Cell<bool>,
    on_view_automation: RefCell<Option<Box<dyn FnOnce()>>>,
    after_view_automation_ack: RefCell<Option<Box<dyn FnOnce()>>>,
    refuse_automation: Cell<bool>,
}
impl Class for Host {
    type Interfaces = (IConnectionPoint,);
}
impl IConnectionPointTrait for Host {
    unsafe fn connect(&self, _other: *mut IConnectionPoint) -> tresult {
        kNotImplemented
    }
    unsafe fn disconnect(&self, _other: *mut IConnectionPoint) -> tresult {
        kNotImplemented
    }
    unsafe fn notify(&self, pointer: *mut IMessage) -> tresult {
        // SAFETY: the adapter retains this standard message for the call.
        let packet = unsafe { message::decode(pointer) };
        assert!(
            self.frames.borrow().len() < 1024,
            "bounded host observation"
        );
        self.frames.borrow_mut().push(packet.clone());
        let route = packet.get("view").filter(|v| !v.is_null());
        if route.is_some()
            && packet["body"]["type"] == "automation"
            && self.faults.refuse_automation.get()
        {
            return kResultFalse;
        }
        if route.is_some() && packet["body"]["type"] == "automation" {
            let callback = self.faults.on_view_automation.borrow_mut().take();
            if let Some(callback) = callback {
                callback();
            }
        }
        if route.is_some()
            && packet["body"]["type"] == "challenge"
            && let Some(id) = self.faults.reenter_offer.take()
        {
            let control = observed(&self.frames, None, "projection");
            assert_eq!(
                send(&self.processor, &offer(&control, id)),
                kResultFalse,
                "a challenge callback cannot replace its active handshake"
            );
        }
        if route.is_some() && packet["body"]["type"] == "reply" && self.faults.refuse_reply.get() {
            return kResultFalse;
        }
        if route.is_some()
            && packet["body"]["type"] == "projection"
            && self.faults.refuse_projection.get()
        {
            return kResultFalse;
        }
        let response = match packet["body"]["type"].as_str() {
            Some("offer") => Some("challenge"),
            Some("challenge") if route.is_some() && !self.faults.defer_confirm.get() => {
                Some("confirm")
            }
            Some("goodbye" | "disconnect") => Some("closed"),
            Some("retired") if !self.faults.defer_retired_ack.get() => Some("retiredAck"),
            Some("automation") if !self.faults.defer_automation_ack.get() => Some("automationAck"),
            _ => None,
        };
        let Some(kind) = response else {
            return kResultOk;
        };
        let mut response = json!({"version":1,"source":host_scope(route.map(|v| v["id"].as_u64().unwrap())),"target":packet["source"],"sequence":0,"body":{"type":kind}});
        if kind == "automationAck" {
            response["body"]["delivery"] = packet["body"]["delivery"].clone();
        }
        if let Some(route) = route {
            response["view"] = json!({"id":route["id"],"parentSource":route["parentTarget"],"parentTarget":route["parentSource"]});
        }
        // SAFETY: the fixture retains the processor and the complete reply.
        let result = unsafe { self.processor.notify(message::packet(&response).as_ptr()) };
        if route.is_some() && kind == "automationAck" {
            let callback = self.faults.after_view_automation_ack.borrow_mut().take();
            if let Some(callback) = callback {
                callback();
            }
        }
        result
    }
}

#[test]
fn abandoned_unconfirmed_view_can_be_replaced_after_its_foreign_callback_returns() {
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    assert_eq!(
        send(&p, &offer(&json!({"source":vec![3;16]}), 1)),
        kNotInitialized,
        "a view requires a bound control connection"
    );
    let frames = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(Faults::default());
    faults.defer_confirm.set(true);
    faults.reenter_offer.set(Some(2));
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults: faults.clone(),
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    let controller = module.class_from::<IEditController>(&factory, &CONTROLLER);
    assert_eq!(
        unsafe { controller.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    assert_eq!(
        send(
            &controller.cast::<IConnectionPoint>().unwrap(),
            &offer(&control, 1)
        ),
        kResultFalse,
        "view packets cannot enter the controller metadata transport"
    );
    assert_eq!(unsafe { controller.terminate() }, kResultOk);
    assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
    assert!(
        !frames
            .borrow()
            .iter()
            .any(|p| p["body"]["type"] == "projection" && p.get("view").is_some())
    );
    let abandoned = observed(&frames, Some(1), "challenge");
    faults.defer_confirm.set(false);
    assert_eq!(
        send(&p, &offer(&control, 2)),
        kResultOk,
        "an abandoned unconfirmed view must not prevent a later attach"
    );
    let current = observed(&frames, Some(2), "projection");
    assert_eq!(
        send(
            &p,
            &packet(
                &control,
                Some((1, &abandoned)),
                0,
                json!({"type":"confirm"})
            )
        ),
        kResultFalse,
        "a late confirmation cannot restore the abandoned view"
    );
    assert_eq!(
        send(&p, &request(&control, Some((2, &current)), 1, 1)),
        kResultOk
    );
    close(&p, &control, 2, &current);
    assert_eq!(send(&p, &request(&control, None, 1, 1)), kResultOk);
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}
fn host_scope(view: Option<u64>) -> [u8; 16] {
    [view.map_or(61, |id| 70 + u8::try_from(id).unwrap()); 16]
}
fn observed(frames: &RefCell<Vec<Value>>, view: Option<u64>, kind: &str) -> Value {
    frames
        .borrow()
        .iter()
        .rev()
        .find(|p| p["body"]["type"] == kind && p.get("view").and_then(|v| v["id"].as_u64()) == view)
        .unwrap_or_else(|| panic!("missing {kind} in projection {view:?}"))
        .clone()
}
fn packet(control: &Value, view: Option<(u64, &Value)>, sequence: u64, body: Value) -> Value {
    let mut value = json!({"version":1,"source":host_scope(view.map(|v| v.0)),"target":view.map_or(&control["source"], |v| &v.1["source"]),"sequence":sequence,"body":body});
    if let Some((id, _)) = view {
        value["view"] =
            json!({"id":id,"parentSource":host_scope(None),"parentTarget":control["source"]});
    }
    value
}
fn request(control: &Value, view: Option<(u64, &Value)>, sequence: u64, id: u64) -> Value {
    command(control, view, sequence, id, "getParameterState", json!([]))
}
fn command(
    control: &Value,
    view: Option<(u64, &Value)>,
    sequence: u64,
    id: u64,
    method: &str,
    args: Value,
) -> Value {
    let projection = view.map_or(control, |v| v.1);
    let bootstrap: Value =
        serde_json::from_str(projection["body"]["frame"].as_str().unwrap()).unwrap();
    packet(
        control,
        view,
        sequence,
        json!({"type":"request","frame":json!({"version":1,"attachmentId":bootstrap["attachmentId"],"requestId":id.to_string(),"method":method,"args":args}).to_string()}),
    )
}

#[test]
fn view_closes_without_cancelling_pending_control_gestures() {
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    let frames = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(Faults::default());
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults: faults.clone(),
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
    let first = observed(&frames, Some(1), "projection");
    assert_eq!(
        send(&p, &request(&control, Some((1, &first)), 1, 1)),
        kResultOk
    );
    faults.defer_automation_ack.set(true);
    assert_eq!(
        send(
            &p,
            &command(
                &control,
                None,
                1,
                1,
                "beginGesture",
                json!(["drums.level", 1])
            )
        ),
        kResultOk
    );
    clock.tick();
    assert_eq!(
        observed(&frames, None, "automation")["body"]["event"],
        json!({"phase":"begin","parameter":0x1003})
    );
    close(&p, &control, 1, &first);
    assert_eq!(send(&p, &offer(&control, 2)), kResultOk);
    let second = observed(&frames, Some(2), "projection");
    assert_eq!(
        send(&p, &request(&control, Some((2, &second)), 1, 1)),
        kResultOk
    );
    for (sequence, method, args) in [
        (2, "setParameter", json!(["drums.level", 0.625, 1])),
        (3, "endGesture", json!(["drums.level", 1])),
    ] {
        assert_eq!(
            send(
                &p,
                &command(&control, None, sequence, sequence, method, args)
            ),
            kResultOk
        );
    }
    faults.defer_automation_ack.set(false);
    clock.tick();
    for (sequence, method, args) in [
        (4, "beginGesture", json!(["drums.level", 1])),
        (5, "setParameter", json!(["drums.level", 0.25, 1])),
        (6, "endGesture", json!(["drums.level", 1])),
    ] {
        assert_eq!(
            send(
                &p,
                &command(&control, None, sequence, sequence, method, args)
            ),
            kResultOk
        );
    }
    clock.tick();
    let mut events = std::collections::BTreeMap::new();
    for frame in frames
        .borrow()
        .iter()
        .filter(|p| p["body"]["type"] == "automation")
    {
        assert!(frame.get("view").is_none());
        events.insert(
            frame["body"]["delivery"].as_u64().unwrap(),
            frame["body"]["event"].clone(),
        );
    }
    assert_eq!(
        events.into_iter().collect::<Vec<_>>(),
        vec![
            (1, json!({"phase":"begin","parameter":0x1003})),
            (2, json!({"phase":"value","parameter":0x1003,"value":0.625})),
            (3, json!({"phase":"end","parameter":0x1003})),
            (4, json!({"phase":"begin","parameter":0x1003})),
            (5, json!({"phase":"value","parameter":0x1003,"value":0.25})),
            (6, json!({"phase":"end","parameter":0x1003})),
        ]
    );
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}
fn send(p: &ComPtr<IConnectionPoint>, value: &Value) -> tresult {
    // SAFETY: all SDK objects and encoded buffers live through this call.
    unsafe { p.notify(message::packet(value).as_ptr()) }
}
fn offer(control: &Value, id: u64) -> Value {
    let mut value = packet(control, Some((id, control)), 0, json!({"type":"offer"}));
    value["target"] = Value::Null;
    value
}
fn close(p: &ComPtr<IConnectionPoint>, control: &Value, id: u64, projection: &Value) {
    for kind in ["closing", "closed"] {
        assert_eq!(
            send(
                p,
                &packet(control, Some((id, projection)), 0, json!({"type":kind}))
            ),
            kResultOk,
            "view {id} must acknowledge {kind} independently of control automation"
        );
    }
}

#[test]
fn reentrant_parent_and_view_teardown_wait_for_the_view_delivery_call_to_return() {
    for (action, after_ack) in ["terminate", "disconnect", "parent-close", "view-close"]
        .into_iter()
        .flat_map(|action| [(action, false), (action, true)])
    {
        let bundle = Bundle::new();
        let module = bundle.load();
        let (clock, factory, _context) = runloop::host(&module);
        let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
        assert_eq!(
            unsafe { processor.initialize(std::ptr::null_mut()) },
            kResultOk
        );
        let p = processor.cast::<IConnectionPoint>().unwrap();
        let frames = Rc::new(RefCell::new(Vec::new()));
        let faults = Rc::new(Faults::default());
        let host = ComWrapper::new(Host {
            processor: Rc::new(p.clone()),
            frames: frames.clone(),
            faults: faults.clone(),
        })
        .to_com_ptr::<IConnectionPoint>()
        .unwrap();
        assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
        let control = observed(&frames, None, "projection");
        assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
        let view = observed(&frames, Some(1), "projection");
        let result = Rc::new(Cell::new(None));
        let observation = result.clone();
        let owner = (*processor).clone();
        let connection = p.clone();
        let peer = host.clone();
        let control_during = control.clone();
        let view_during = view.clone();
        let callback: Box<dyn FnOnce()> = Box::new(move || {
            let value = match action {
                "terminate" => unsafe { owner.terminate() },
                "disconnect" => unsafe { connection.disconnect(peer.as_ptr()) },
                "parent-close" => send(
                    &connection,
                    &packet(&control_during, None, 0, json!({"type":"closed"})),
                ),
                _ => {
                    let closing = send(
                        &connection,
                        &packet(
                            &control_during,
                            Some((1, &view_during)),
                            0,
                            json!({"type":"closing"}),
                        ),
                    );
                    if closing != kResultOk {
                        observation.set(Some(closing));
                        return;
                    }
                    send(
                        &connection,
                        &packet(
                            &control_during,
                            Some((1, &view_during)),
                            0,
                            json!({"type":"closed"}),
                        ),
                    )
                }
            };
            observation.set(Some(value));
        });
        if after_ack {
            *faults.after_view_automation_ack.borrow_mut() = Some(callback);
        } else {
            *faults.on_view_automation.borrow_mut() = Some(callback);
        }
        assert_eq!(
            send(
                &p,
                &command(
                    &control,
                    Some((1, &view)),
                    1,
                    1,
                    "setParameter",
                    json!(["drums.level", 0.375, 1])
                )
            ),
            kResultOk
        );
        clock.tick();
        assert_eq!(
            result.get(),
            Some(kResultFalse),
            "{action} after_ack={after_ack} must wait for the active view delivery call"
        );
        assert_eq!(
            clock.handlers.borrow().len(),
            1,
            "reentrant teardown cannot unregister the instrument service"
        );
        if action == "view-close" {
            assert_eq!(
                send(
                    &p,
                    &packet(&control, Some((1, &view)), 0, json!({"type":"closed"}))
                ),
                kResultOk,
                "closure succeeds after the foreign delivery call returns"
            );
        } else {
            let events = frames
                .borrow()
                .iter()
                .filter(|p| p["body"]["type"] == "automation")
                .map(|p| p["body"].clone())
                .collect::<Vec<_>>();
            assert_eq!(
                events,
                vec![
                    json!({"type":"automation","delivery":1,"event":{"phase":"begin","parameter":0x1003}}),
                    json!({"type":"automation","delivery":2,"event":{"phase":"value","parameter":0x1003,"value":0.375}}),
                    json!({"type":"automation","delivery":3,"event":{"phase":"end","parameter":0x1003}}),
                ]
            );
        }
        assert_eq!(unsafe { processor.terminate() }, kResultOk);
        assert!(clock.handlers.borrow().is_empty());
    }
}

#[test]
fn queued_view_delivery_retried_by_a_reply_keeps_teardown_fenced_after_inline_ack() {
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    let frames = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(Faults::default());
    faults.refuse_automation.set(true);
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults: faults.clone(),
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
    let view = observed(&frames, Some(1), "projection");
    assert_eq!(
        send(
            &p,
            &command(
                &control,
                Some((1, &view)),
                1,
                1,
                "setParameter",
                json!(["drums.level", 0.375, 1])
            )
        ),
        kResultOk
    );
    clock.tick();
    let result = Rc::new(RefCell::new(None));
    let observation = result.clone();
    let owner = (*processor).clone();
    let connection = p.clone();
    let control_during = control.clone();
    let view_during = view.clone();
    *faults.after_view_automation_ack.borrow_mut() = Some(Box::new(move || {
        let parent = unsafe { owner.terminate() };
        let closing = send(
            &connection,
            &packet(
                &control_during,
                Some((1, &view_during)),
                0,
                json!({"type":"closing"}),
            ),
        );
        let closed = send(
            &connection,
            &packet(
                &control_during,
                Some((1, &view_during)),
                0,
                json!({"type":"closed"}),
            ),
        );
        *observation.borrow_mut() = Some((parent, closing, closed));
    }));
    faults.refuse_automation.set(false);
    assert_eq!(
        send(&p, &request(&control, Some((1, &view)), 2, 2)),
        kResultOk
    );
    assert_eq!(
        *result.borrow(),
        Some((kResultFalse, kResultOk, kResultFalse)),
        "a queued automation retried by a reply pump remains active after its inline Ack"
    );
    assert_eq!(clock.handlers.borrow().len(), 1);
    assert_eq!(
        send(
            &p,
            &packet(&control, Some((1, &view)), 0, json!({"type":"closed"}))
        ),
        kResultOk
    );
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}

#[test]
fn view_automation_uses_its_own_delivery_stream_and_cancellation_preserves_control_events() {
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    let frames = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(Faults::default());
    faults.defer_automation_ack.set(true);
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults,
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
    let first = observed(&frames, Some(1), "projection");
    for (view, sequence, method, args) in [
        (
            Some((1, &first)),
            1,
            "beginGesture",
            json!(["drums.level", 1]),
        ),
        (None, 1, "beginGesture", json!(["drums.pan", 1])),
        (
            Some((1, &first)),
            2,
            "setParameter",
            json!(["drums.level", 0.625, 1]),
        ),
        (None, 2, "setParameter", json!(["drums.pan", 0.25, 1])),
        (
            Some((1, &first)),
            3,
            "endGesture",
            json!(["drums.level", 1]),
        ),
        (None, 3, "endGesture", json!(["drums.pan", 1])),
    ] {
        assert_eq!(
            send(
                &p,
                &command(&control, view, sequence, sequence, method, args)
            ),
            kResultOk,
            "view automation must be admitted through its own shared attachment"
        );
        let reply = observed(&frames, view.map(|v| v.0), "reply");
        assert_eq!(reply["sequence"], sequence);
        let reply: Value = serde_json::from_str(reply["body"]["frame"].as_str().unwrap()).unwrap();
        assert_eq!(reply["status"], "accepted");
    }
    clock.tick();
    assert_eq!(
        send(
            &p,
            &packet(
                &control,
                None,
                0,
                json!({"type":"automationAck","delivery":1})
            )
        ),
        kResultFalse,
        "control Ack1 cannot consume view delivery1"
    );
    for (view, delivery, event) in [
        (
            Some((1, &first)),
            1,
            json!({"phase":"begin","parameter":0x1003}),
        ),
        (None, 1, json!({"phase":"begin","parameter":0x1004})),
        (
            Some((1, &first)),
            2,
            json!({"phase":"value","parameter":0x1003,"value":0.625}),
        ),
        (
            None,
            2,
            json!({"phase":"value","parameter":0x1004,"value":0.25}),
        ),
        (
            Some((1, &first)),
            3,
            json!({"phase":"end","parameter":0x1003}),
        ),
        (None, 3, json!({"phase":"end","parameter":0x1004})),
    ] {
        clock.tick();
        let frame = observed(&frames, view.map(|v| v.0), "automation");
        assert_eq!(
            frame["body"],
            json!({"type":"automation","delivery":delivery,"event":event})
        );
        assert_eq!(
            send(
                &p,
                &packet(
                    &control,
                    view,
                    0,
                    json!({"type":"automationAck","delivery":delivery})
                )
            ),
            kResultOk
        );
    }
    for (view, sequence, method, args) in [
        (None, 4, "beginGesture", json!(["drums.pan", 1])),
        (
            Some((1, &first)),
            4,
            "beginGesture",
            json!(["drums.level", 1]),
        ),
        (None, 5, "setParameter", json!(["drums.pan", 0.75, 1])),
        (
            Some((1, &first)),
            5,
            "setParameter",
            json!(["drums.level", 0.25, 1]),
        ),
    ] {
        assert_eq!(
            send(
                &p,
                &command(&control, view, sequence, sequence, method, args)
            ),
            kResultOk
        );
    }
    clock.tick();
    assert_eq!(
        observed(&frames, None, "automation")["body"],
        json!({"type":"automation","delivery":4,"event":{"phase":"begin","parameter":0x1004}})
    );
    let view_count = frames
        .borrow()
        .iter()
        .filter(|p| p["body"]["type"] == "automation" && p["view"]["id"] == 1)
        .count();
    close(&p, &control, 1, &first);
    assert_eq!(
        send(
            &p,
            &packet(
                &control,
                Some((1, &first)),
                0,
                json!({"type":"automationAck","delivery":3})
            )
        ),
        kResultFalse
    );
    assert_eq!(
        send(
            &p,
            &command(&control, None, 6, 6, "endGesture", json!(["drums.pan", 1]))
        ),
        kResultOk
    );
    for (delivery, event) in [
        (4, json!({"phase":"begin","parameter":0x1004})),
        (5, json!({"phase":"value","parameter":0x1004,"value":0.75})),
        (6, json!({"phase":"end","parameter":0x1004})),
    ] {
        clock.tick();
        assert_eq!(
            observed(&frames, None, "automation")["body"],
            json!({"type":"automation","delivery":delivery,"event":event})
        );
        assert_eq!(
            send(
                &p,
                &packet(
                    &control,
                    None,
                    0,
                    json!({"type":"automationAck","delivery":delivery})
                )
            ),
            kResultOk
        );
    }
    assert_eq!(
        frames
            .borrow()
            .iter()
            .filter(|p| p["body"]["type"] == "automation" && p["view"]["id"] == 1)
            .count(),
        view_count,
        "cancelled view events cannot reach the host after retirement"
    );
    assert_eq!(send(&p, &offer(&control, 2)), kResultOk);
    let second = observed(&frames, Some(2), "projection");
    assert_eq!(
        send(
            &p,
            &command(
                &control,
                Some((2, &second)),
                1,
                1,
                "setParameter",
                json!(["drums.level", 0.25, 1])
            )
        ),
        kResultOk
    );
    clock.tick();
    assert_eq!(
        observed(&frames, Some(2), "automation")["body"],
        json!({"type":"automation","delivery":1,"event":{"phase":"begin","parameter":0x1003}})
    );
    // This fixture records packets without calling IComponentHandler. It has
    // accepted no host Begin, so its certificate can cancel the pending flight.
    close(&p, &control, 2, &second);
    assert_eq!(
        send(
            &p,
            &command(
                &control,
                None,
                7,
                7,
                "setParameter",
                json!(["drums.pan", 0.5, 1])
            )
        ),
        kResultOk
    );
    for (delivery, event) in [
        (7, json!({"phase":"begin","parameter":0x1004})),
        (8, json!({"phase":"value","parameter":0x1004,"value":0.5})),
        (9, json!({"phase":"end","parameter":0x1004})),
    ] {
        clock.tick();
        assert_eq!(
            observed(&frames, None, "automation")["body"],
            json!({"type":"automation","delivery":delivery,"event":event})
        );
        assert_eq!(
            send(
                &p,
                &packet(
                    &control,
                    Some((2, &second)),
                    0,
                    json!({"type":"automationAck","delivery":1})
                )
            ),
            kResultFalse
        );
        assert_eq!(
            send(
                &p,
                &packet(
                    &control,
                    None,
                    0,
                    json!({"type":"automationAck","delivery":delivery})
                )
            ),
            kResultOk
        );
    }
    assert_eq!(send(&p, &offer(&control, 3)), kResultOk);
    let third = observed(&frames, Some(3), "projection");
    assert_eq!(
        send(
            &p,
            &command(
                &control,
                Some((3, &third)),
                1,
                1,
                "setParameter",
                json!(["drums.level", 0.75, 1])
            )
        ),
        kResultOk
    );
    for (delivery, event) in [
        (1, json!({"phase":"begin","parameter":0x1003})),
        (2, json!({"phase":"value","parameter":0x1003,"value":0.75})),
        (3, json!({"phase":"end","parameter":0x1003})),
    ] {
        clock.tick();
        assert_eq!(
            observed(&frames, Some(3), "automation")["body"],
            json!({"type":"automation","delivery":delivery,"event":event})
        );
        assert_eq!(
            send(
                &p,
                &packet(
                    &control,
                    Some((3, &third)),
                    0,
                    json!({"type":"automationAck","delivery":delivery})
                )
            ),
            kResultOk
        );
    }
    assert_eq!(clock.handlers.borrow().len(), 1);
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}

#[test]
fn disposable_view_connection_has_independent_shared_identity_and_preserves_control_service() {
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    let frames = Rc::new(RefCell::new(Vec::new()));
    let faults = Rc::new(Faults::default());
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults: faults.clone(),
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert!(
        host.cast::<IEditController>().is_none(),
        "only standard host messages connect the projections"
    );
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    let control_bootstrap: Value =
        serde_json::from_str(control["body"]["frame"].as_str().unwrap()).unwrap();
    assert_eq!(send(&p, &request(&control, None, 1, 1)), kResultOk);
    let initial = observed(&frames, None, "reply");
    let initial: Value = serde_json::from_str(initial["body"]["frame"].as_str().unwrap()).unwrap();

    for field in ["id", "parentSource", "parentTarget"] {
        let mut bad = offer(&control, 1);
        bad["view"][field] = if field == "id" {
            json!(0)
        } else {
            json!(vec![9; 16])
        };
        assert_eq!(send(&p, &bad), kResultFalse, "reject forged {field}");
    }
    assert_eq!(
        send(&p, &request(&control, Some((1, &control)), 1, 1)),
        kResultFalse
    );
    faults.refuse_projection.set(true);
    assert_eq!(
        send(&p, &offer(&control, 1)),
        kResultOk,
        "a control-bound disposable view offer must bind over standard interfaces"
    );
    let first = observed(&frames, Some(1), "projection");
    let first_bootstrap: Value =
        serde_json::from_str(first["body"]["frame"].as_str().unwrap()).unwrap();
    assert_eq!(
        first_bootstrap["instanceId"],
        control_bootstrap["instanceId"]
    );
    assert_ne!(
        first_bootstrap["attachmentId"],
        control_bootstrap["attachmentId"]
    );
    assert_eq!(first_bootstrap["nextRequestId"], "1");
    assert_ne!(first["source"], control["source"]);
    clock.tick();
    assert_eq!(
        observed(&frames, Some(1), "projection")["body"],
        first["body"],
        "retrying a refused bootstrap preserves its shared attachment"
    );
    faults.refuse_projection.set(false);
    clock.tick();
    for frame in [
        "{".to_string(),
        json!({"args":[]}).to_string(),
        " ".repeat(512 * 1024 + 1),
    ] {
        let mut invalid = request(&control, Some((1, &first)), 1, 1);
        invalid["body"]["frame"] = json!(frame);
        assert_eq!(
            send(&p, &invalid),
            kInvalidArgument,
            "malformed/oversized snapshot preserves the next request"
        );
    }
    assert_eq!(
        send(&p, &offer(&control, 2)),
        kResultFalse,
        "a live view cannot be replaced"
    );
    for field in ["source", "target"] {
        let mut bad = request(&control, Some((1, &first)), 1, 1);
        bad[field] = json!(vec![9; 16]);
        assert_eq!(send(&p, &bad), kResultFalse, "reject forged {field}");
    }
    let mut wrong_owner = request(&control, Some((1, &first)), 1, 1);
    let mut frame: Value =
        serde_json::from_str(wrong_owner["body"]["frame"].as_str().unwrap()).unwrap();
    frame["attachmentId"] = control_bootstrap["attachmentId"].clone();
    wrong_owner["body"]["frame"] = json!(frame.to_string());
    assert_eq!(send(&p, &wrong_owner), kResultFalse);
    assert_eq!(
        send(&p, &request(&control, Some((1, &first)), 0, 1)),
        kInvalidArgument
    );
    assert_eq!(
        send(
            &p,
            &packet(&control, Some((1, &first)), 0, json!({"type":"closed"}))
        ),
        kResultFalse
    );
    assert_eq!(
        send(
            &p,
            &packet(&control, Some((1, &first)), 0, json!({"type":"retiredAck"}))
        ),
        kResultFalse
    );
    assert_eq!(
        send(
            &p,
            &packet(
                &control,
                Some((1, &first)),
                0,
                json!({"type":"automationAck","delivery":1})
            )
        ),
        kResultFalse
    );
    clock.tick();
    assert_eq!(
        send(&p, &request(&control, Some((1, &first)), 1, 1)),
        kResultOk
    );
    let reply = observed(&frames, Some(1), "reply");
    let reply: Value = serde_json::from_str(reply["body"]["frame"].as_str().unwrap()).unwrap();
    assert_eq!(reply["result"], initial["result"]);
    assert_eq!(send(&p, &request(&control, None, 2, 2)), kResultOk);

    faults.defer_retired_ack.set(true);
    assert_eq!(
        send(
            &p,
            &packet(&control, Some((1, &first)), 0, json!({"type":"closing"}))
        ),
        kResultOk
    );
    clock.tick();
    assert_eq!(
        send(
            &p,
            &packet(&control, Some((1, &first)), 0, json!({"type":"closed"}))
        ),
        kResultOk
    );
    clock.tick();
    assert_eq!(
        send(
            &p,
            &packet(&control, Some((1, &first)), 0, json!({"type":"closed"}))
        ),
        kResultOk,
        "a repeated close certificate is idempotent while its retirement reply is pending"
    );
    assert_eq!(
        send(&p, &offer(&control, 2)),
        kResultFalse,
        "retain a closing connection until host acknowledgement"
    );
    faults.defer_retired_ack.set(false);
    clock.tick();
    clock.tick();
    assert_eq!(
        send(&p, &request(&control, Some((1, &first)), 2, 2)),
        kResultFalse
    );
    assert_eq!(send(&p, &request(&control, None, 3, 3)), kResultOk);
    assert_eq!(
        clock.handlers.borrow().len(),
        1,
        "the instrument service outlives the view connection"
    );

    assert_eq!(send(&p, &offer(&control, 2)), kResultOk);
    let second = observed(&frames, Some(2), "projection");
    let second_bootstrap: Value =
        serde_json::from_str(second["body"]["frame"].as_str().unwrap()).unwrap();
    assert_eq!(
        second_bootstrap["instanceId"],
        control_bootstrap["instanceId"]
    );
    assert_ne!(
        second_bootstrap["attachmentId"],
        first_bootstrap["attachmentId"]
    );
    assert_eq!(
        send(&p, &request(&control, Some((2, &second)), 1, 1)),
        kResultOk
    );
    assert_eq!(
        send(&p, &request(&control, Some((1, &first)), 2, 2)),
        kResultFalse
    );
    assert_eq!(send(&p, &request(&control, None, 4, 4)), kResultOk);
    faults.refuse_reply.set(true);
    for id in 2..=9 {
        assert_eq!(
            send(&p, &request(&control, Some((2, &second)), id, id)),
            kResultOk
        );
    }
    assert_eq!(
        send(&p, &request(&control, Some((2, &second)), 10, 10)),
        kResultFalse,
        "reply room is reserved before command admission"
    );
    faults.refuse_reply.set(false);
    clock.tick();
    assert_eq!(
        send(&p, &request(&control, Some((2, &second)), 10, 10)),
        kResultOk
    );
    close(&p, &control, 2, &second);
    for id in 3..=22 {
        assert_eq!(send(&p, &offer(&control, id)), kResultOk);
        let projection = observed(&frames, Some(id), "projection");
        assert_eq!(
            send(&p, &request(&control, Some((id, &projection)), 1, 1)),
            kResultOk,
            "closed views release the bounded shared attachment lease"
        );
        close(&p, &control, id, &projection);
    }
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}

#[test]
fn native_selection_results_require_the_scoped_permit_and_preserve_once_only_outcomes() {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    let frames = Rc::new(RefCell::new(Vec::new()));
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults: Rc::new(Faults::default()),
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
    let view = observed(&frames, Some(1), "projection");
    let mut serial = 0;
    let mut command_reply = |method: &str, args: Value| {
        serial += 1;
        assert_eq!(
            send(
                &p,
                &command(&control, Some((1, &view)), serial, serial, method, args)
            ),
            kResultOk
        );
        let reply = observed(&frames, Some(1), "reply");
        let value: Value = serde_json::from_str(reply["body"]["frame"].as_str().unwrap()).unwrap();
        assert_eq!(value["status"], "accepted", "{value}");
        value["result"].clone()
    };
    let first = command_reply("chooseSamplerFiles", json!([]));
    assert_eq!(first["phase"], "choosing");
    let native = |request, result| {
        packet(
            &control,
            Some((1, &view)),
            0,
            json!({"type":"nativeSelection","request":request,"result":result}),
        )
    };
    let mut foreign = native(1, json!({"status":"cancelled"}));
    foreign.as_object_mut().unwrap().remove("view");
    foreign["source"] = json!(host_scope(None));
    foreign["target"] = control["source"].clone();
    assert_eq!(
        send(&p, &foreign),
        kNotImplemented,
        "metadata projection cannot acquire native files"
    );
    assert_eq!(
        send(&p, &native(0, json!({"status":"cancelled"}))),
        kInvalidArgument
    );
    assert_eq!(
        send(&p, &native(2, json!({"status":"cancelled"}))),
        kResultFalse
    );
    for paths in [
        json!([]),
        json!([[]]),
        json!([[0]]),
        json!([vec![1u8; 4096]]),
        json!(vec![vec![1u8]; 17]),
    ] {
        assert_eq!(
            send(&p, &native(1, json!({"status":"selected","paths":paths}))),
            kInvalidArgument,
            "malformed acquisition cannot consume the live permit"
        );
    }
    let unavailable = native(1, json!({"status":"unavailable"}));
    assert_eq!(send(&p, &unavailable), kResultOk);
    assert_eq!(send(&p, &unavailable), kResultOk);
    assert_eq!(
        send(&p, &native(1, json!({"status":"cancelled"}))),
        kResultFalse,
        "conflicting duplicate cannot change the retained outcome"
    );
    let status = command_reply("getSamplerSelectionStatus", json!([first["selectionId"]]));
    assert_eq!(status["phase"], "failed");
    assert_eq!(status["error"], "nativeUnavailable");
    for (request, result, phase, error) in [
        (
            3,
            json!({"status":"invalidFiles"}),
            "failed",
            Some("fileCount"),
        ),
        (5, json!({"status":"cancelled"}), "cancelled", None),
        (
            7,
            json!({"status":"selected","paths":[b"/missing/dandrum-native-file.wav".to_vec()]}),
            "failed",
            Some("invalidFile"),
        ),
    ] {
        let choice = command_reply("chooseSamplerFiles", json!([]));
        assert_eq!(choice["phase"], "choosing");
        assert_eq!(send(&p, &native(request, result)), kResultOk);
        let status = command_reply("getSamplerSelectionStatus", json!([choice["selectionId"]]));
        assert_eq!(status["phase"], phase);
        if let Some(error) = error {
            assert_eq!(status["error"], error);
        }
        assert_eq!(
            send(&p, &unavailable),
            kResultFalse,
            "old native outcomes cannot affect a newer selection"
        );
    }
    let root = tempfile::tempdir().unwrap();
    let directory = root
        .path()
        .join(std::ffi::OsString::from_vec(b"native-\xff".to_vec()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("selected.wav");
    let wav: &[u8] = &[
        82, 73, 70, 70, 52, 0, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0, 2, 0, 0,
        125, 0, 0, 0, 244, 1, 0, 4, 0, 16, 0, 100, 97, 116, 97, 16, 0, 0, 0, 0, 160, 0, 64, 0, 32,
        0, 224, 0, 192, 0, 16, 0, 64, 0, 160,
    ];
    std::fs::write(&path, wav).unwrap();
    let choice = command_reply("chooseSamplerFiles", json!([]));
    let selected = native(
        9,
        json!({"status":"selected","paths":[path.as_os_str().as_bytes()]}),
    );
    assert_eq!(send(&p, &selected), kResultOk);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let ready = loop {
        clock.tick();
        let status = command_reply("getSamplerSelectionStatus", json!([choice["selectionId"]]));
        if status["phase"] == "ready" {
            break status;
        }
        assert_eq!(status["phase"], "preparing");
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert_eq!(
        ready["files"][0]["contentSha256"],
        "2e484972f38876c961b3c23fb4952487dce3e18501c7fb0efd1b8cb7011734d5"
    );
    assert_eq!(ready["files"][0]["encodedBytes"], 60);
    std::fs::remove_file(&path).unwrap();
    assert_eq!(
        send(&p, &selected),
        kResultOk,
        "retry uses its retained receipt after source removal"
    );
    assert_eq!(
        command_reply("getSamplerSelectionStatus", json!([choice["selectionId"]])),
        ready
    );
    let pending = command_reply("chooseSamplerFiles", json!([]));
    assert_eq!(pending["phase"], "choosing");
    let pending_request = serial;
    for args in [json!([]), json!(["/browser/supplied/path.wav"])] {
        serial += 1;
        assert_eq!(
            send(
                &p,
                &command(
                    &control,
                    Some((1, &view)),
                    serial,
                    serial,
                    "chooseSamplerFiles",
                    args
                )
            ),
            kResultOk
        );
        let reply = observed(&frames, Some(1), "reply");
        let reply: Value = serde_json::from_str(reply["body"]["frame"].as_str().unwrap()).unwrap();
        assert_eq!(
            reply["status"], "rejected",
            "busy or browser path acquisition must not gain a native permit"
        );
    }
    assert_eq!(
        send(&p, &native(pending_request, json!({"status":"cancelled"}))),
        kResultOk,
        "rejected acquisition preserves the original permit"
    );
    close(&p, &control, 1, &view);
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}

#[test]
fn v3_files_choose_completes_native_selection_status_and_release() {
    use std::os::unix::ffi::OsStrExt;
    let bundle = Bundle::new();
    let module = bundle.load();
    let (clock, factory, _context) = runloop::host(&module);
    let processor = module.class_from::<IComponent>(&factory, &PROCESSOR);
    assert_eq!(
        unsafe { processor.initialize(std::ptr::null_mut()) },
        kResultOk
    );
    let p = processor.cast::<IConnectionPoint>().unwrap();
    let frames = Rc::new(RefCell::new(Vec::new()));
    let host = ComWrapper::new(Host {
        processor: Rc::new(p.clone()),
        frames: frames.clone(),
        faults: Rc::new(Faults::default()),
    })
    .to_com_ptr::<IConnectionPoint>()
    .unwrap();
    assert_eq!(unsafe { p.connect(host.as_ptr()) }, kResultOk);
    let control = observed(&frames, None, "projection");
    assert_eq!(send(&p, &offer(&control, 1)), kResultOk);
    let view = observed(&frames, Some(1), "projection");
    let bootstrap: Value =
        serde_json::from_str(view["body"]["frame"].as_str().unwrap()).unwrap();

    let mut serial = 0u64;
    let mut send_v3 = |method: &str, params: Value| {
        serial += 1;
        let frame = json!({
            "version": 3,
            "attachmentId": bootstrap["attachmentId"],
            "requestId": serial.to_string(),
            "method": method,
            "params": params,
        })
        .to_string();
        assert_eq!(
            send(
                &p,
                &packet(
                    &control,
                    Some((1, &view)),
                    serial,
                    json!({"type": "request", "frame": frame}),
                )
            ),
            kResultOk
        );
        let reply = observed(&frames, Some(1), "reply");
        let parsed: Value = serde_json::from_str(reply["body"]["frame"].as_str().unwrap()).unwrap();
        assert_eq!(parsed["version"], 3, "{parsed}");
        assert_eq!(parsed["status"], "ok", "{parsed}");
        parsed["result"].clone()
    };

    let choice = send_v3("files.choose", json!({}));
    assert_eq!(choice["phase"], "choosing");

    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("v3-selected.wav");
    let wav: &[u8] = &[
        82, 73, 70, 70, 52, 0, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0, 2, 0, 0,
        125, 0, 0, 0, 244, 1, 0, 4, 0, 16, 0, 100, 97, 116, 97, 16, 0, 0, 0, 0, 160, 0, 64, 0, 32,
        0, 224, 0, 192, 0, 16, 0, 64, 0, 160,
    ];
    std::fs::write(&path, wav).unwrap();

    assert_eq!(
        send(
            &p,
            &packet(
                &control,
                Some((1, &view)),
                0,
                json!({
                    "type": "nativeSelection",
                    "request": 1,
                    "result": {"status": "selected", "paths": [path.as_os_str().as_bytes()]},
                }),
            )
        ),
        kResultOk
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let ready = loop {
        clock.tick();
        let status = send_v3("files.status", json!({"selectionId": choice["selectionId"]}));
        if status["phase"] == "ready" {
            break status;
        }
        assert_eq!(status["phase"], "preparing");
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    };
    assert_eq!(
        ready["files"][0]["contentSha256"],
        "2e484972f38876c961b3c23fb4952487dce3e18501c7fb0efd1b8cb7011734d5"
    );
    assert_eq!(ready["files"][0]["encodedBytes"], 60);

    let released = send_v3("files.release", json!({"selectionId": choice["selectionId"]}));
    assert_eq!(released["phase"], "released");

    let second = send_v3("files.choose", json!({}));
    assert_eq!(second["phase"], "choosing");
    assert_eq!(
        send(
            &p,
            &packet(
                &control,
                Some((1, &view)),
                0,
                json!({
                    "type": "nativeSelection",
                    "request": serial,
                    "result": {"status": "cancelled"},
                }),
            )
        ),
        kResultOk
    );

    close(&p, &control, 1, &view);
    assert_eq!(unsafe { processor.terminate() }, kResultOk);
    assert!(clock.handlers.borrow().is_empty());
}
