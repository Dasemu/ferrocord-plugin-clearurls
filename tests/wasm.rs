//! Loads the built `.wasm` with `wasmi` under Ferrocord's documented limits
//! (16 MiB memory, 20 M fuel for a transform) and drives the real hooks.
//!
//! Build first: `cargo build --release --target wasm32-unknown-unknown`.
//! Without the module the test skips, unless `CLEARURLS_EXPECT_WASM=1` (CI).

use std::path::PathBuf;

use ferrocord_plugin_sdk::abi::{self, CommandInput, TransformInput, TransformOutput, hook};
use wasmi::{Caller, Engine, Extern, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

struct Env {
    pending: Vec<u8>,
    limits: StoreLimits,
    toasts: Vec<String>,
}

fn wasm_path() -> PathBuf {
    if let Some(p) = std::env::var_os("CLEARURLS_WASM") {
        return p.into();
    }
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target"));
    target.join("wasm32-unknown-unknown/release/clearurls.wasm")
}

fn mem(c: &mut Caller<'_, Env>) -> wasmi::Memory {
    c.get_export("memory")
        .and_then(Extern::into_memory)
        .unwrap()
}

struct Plugin {
    store: Store<Env>,
    alloc: wasmi::TypedFunc<i32, i32>,
    call: wasmi::TypedFunc<(i32, i32, i32), i64>,
    memory: wasmi::Memory,
}

fn load() -> Option<Plugin> {
    let path = wasm_path();
    let Ok(bytes) = std::fs::read(&path) else {
        assert!(
            std::env::var_os("CLEARURLS_EXPECT_WASM").is_none(),
            "{} not built",
            path.display()
        );
        eprintln!("skipping: {} not built", path.display());
        return None;
    };
    assert!(
        bytes.len() < 8 * 1024 * 1024,
        "plugin.wasm over the 8 MiB cap"
    );
    let mut cfg = wasmi::Config::default();
    cfg.consume_fuel(true).wasm_multi_memory(false);
    let engine = Engine::new(&cfg);
    let module = Module::new(&engine, &bytes).unwrap();
    let mut linker = Linker::<Env>::new(&engine);
    linker
        .func_wrap(
            abi::IMPORT_MODULE,
            "host_call",
            |mut c: Caller<'_, Env>, op: i32, ptr: i32, len: i32| -> i32 {
                let m = mem(&mut c);
                let (data, env) = m.data_and_store_mut(&mut c);
                let input = &data[ptr as usize..ptr as usize + len as usize];
                match op {
                    abi::op::GET_SETTING => {
                        // Every setting reads as nil: the manifest defaults apply.
                        env.pending = vec![0xc0];
                        1
                    }
                    abi::op::TOAST => {
                        let t: abi::TextReq = abi::decode(input).unwrap();
                        env.toasts.push(t.text);
                        env.pending.clear();
                        0
                    }
                    abi::op::LOG => 0,
                    other => panic!(
                        "unexpected host op {other}: the manifest grants only transform_outgoing"
                    ),
                }
            },
        )
        .unwrap();
    linker
        .func_wrap(
            abi::IMPORT_MODULE,
            "host_take",
            |mut c: Caller<'_, Env>, ptr: i32, len: i32| -> i32 {
                let m = mem(&mut c);
                let (data, env) = m.data_and_store_mut(&mut c);
                let n = (len as usize).min(env.pending.len());
                data[ptr as usize..ptr as usize + n].copy_from_slice(&env.pending[..n]);
                env.pending.clear();
                n as i32
            },
        )
        .unwrap();
    let mut store = Store::new(
        &engine,
        Env {
            pending: Vec::new(),
            limits: StoreLimitsBuilder::new()
                .memory_size(16 * 1024 * 1024)
                .memories(1)
                .instances(1)
                .build(),
            toasts: Vec::new(),
        },
    );
    store.limiter(|e| &mut e.limits);
    store.set_fuel(50_000_000).unwrap();
    let inst = linker.instantiate_and_start(&mut store, &module).unwrap();
    let version = inst
        .get_typed_func::<(), i32>(&store, "fc_abi_version")
        .unwrap()
        .call(&mut store, ())
        .unwrap();
    assert_eq!(version, abi::ABI_VERSION as i32);
    Some(Plugin {
        alloc: inst.get_typed_func(&store, "fc_alloc").unwrap(),
        call: inst.get_typed_func(&store, "fc_call").unwrap(),
        memory: inst.get_memory(&store, "memory").unwrap(),
        store,
    })
}

impl Plugin {
    /// Runs a hook under `fuel`; returns the output bytes and the fuel used.
    fn run(&mut self, hook: i32, payload: &[u8], fuel: u64) -> (Option<Vec<u8>>, u64) {
        self.store.set_fuel(fuel).unwrap();
        let ptr = self
            .alloc
            .call(&mut self.store, payload.len() as i32)
            .unwrap();
        self.memory.data_mut(&mut self.store)[ptr as usize..ptr as usize + payload.len()]
            .copy_from_slice(payload);
        let r = self
            .call
            .call(&mut self.store, (hook, ptr, payload.len() as i32))
            .unwrap();
        let used = fuel - self.store.get_fuel().unwrap();
        if r == 0 || r == -1 {
            return (None, used);
        }
        let (p, l) = abi::unpack(r);
        let out = self.memory.data(&self.store)[p as usize..(p + l) as usize].to_vec();
        (Some(out), used)
    }

    fn transform_full(&mut self, text: &str) -> TransformOutput {
        let input = abi::encode(&TransformInput {
            channel_id: 1,
            text: text.into(),
        })
        .unwrap();
        let (out, _) = self.run(hook::TRANSFORM, &input, 20_000_000);
        abi::decode(&out.expect("transform output")).unwrap()
    }

    fn transform(&mut self, text: &str) -> (Option<String>, u64) {
        let input = abi::encode(&TransformInput {
            channel_id: 1,
            text: text.into(),
        })
        .unwrap();
        let (out, used) = self.run(hook::TRANSFORM, &input, 20_000_000);
        let out: TransformOutput = abi::decode(&out.expect("transform output")).unwrap();
        (out.text, used)
    }
}

#[test]
fn wasm_loads_and_transforms_within_limits() {
    let Some(mut p) = load() else { return };
    let (out, used) = p.transform("look https://www.youtube.com/watch?v=abc&si=xyz&t=5, nice");
    assert_eq!(
        out.as_deref(),
        Some("look https://www.youtube.com/watch?v=abc&t=5, nice")
    );
    assert!(used < 1_000_000, "a short message used {used} fuel");
    assert_eq!(p.transform("nothing to do").0, None);
}

#[test]
fn wasm_big_message_stays_inside_the_fuel_budget() {
    let Some(mut p) = load() else { return };
    // Discord caps messages at 2000 (4000 with Nitro) characters: 100 links
    // of ~40 characters is the worst realistic case. Budget: 20 M fuel.
    let one = "https://example.com/p?utm_source=a&id=1 ";
    let text = one.repeat(100);
    let (out, used) = p.transform(&text);
    assert_eq!(out.unwrap(), "https://example.com/p?id=1 ".repeat(100));
    eprintln!("fuel for 100 links: {used}");
    assert!(used < 10_000_000, "used {used}");
    // Worst case: the largest accepted message made of links only.
    let text = one.repeat(400);
    let (_, used) = p.transform(&text);
    eprintln!("fuel for 400 links (capped at 100): {used}");
    assert!(used < 20_000_000, "used {used}");
    // Plain prose of 4000 characters.
    let (out, used) = p.transform(&"lorem ipsum dolor ".repeat(222));
    assert_eq!(out, None);
    eprintln!("fuel for 4000 plain chars: {used}");
    assert!(used < 10_000_000, "used {used}");
}

#[test]
fn wasm_command_toasts_a_cleaned_link() {
    let Some(mut p) = load() else { return };
    let input = abi::encode(&CommandInput {
        name: "clearurls".into(),
        args: "test https://x.com/u/status/1?s=20".into(),
        channel_id: 1,
        guild_id: None,
    })
    .unwrap();
    p.run(hook::COMMAND, &input, 100_000_000);
    assert_eq!(p.store.data().toasts, ["Cleaned: https://x.com/u/status/1"]);
}

#[test]
fn wasm_transform_carries_a_notice() {
    let Some(mut p) = load() else { return };
    let out = p.transform_full("a https://e.com/?utm_x=1 b https://e.com/?fbclid=2");
    assert_eq!(out.notice.as_deref(), Some("2 links cleaned"));
    let out = p.transform_full("https://e.com/ok");
    assert_eq!(out, TransformOutput::default());
}
