use core::ffi::{c_char, CStr};
use alloc::{boxed::Box, rc::Rc};

use crate::{
    config::Config,
    device::device_memory::DeviceMemory,
    difftest::difftest_trait::Difftest,
    rv64core::{
        bus::{Bus, DeviceType},
        cpu_core::{CpuCore, CpuCoreBuild, CpuState},
    },
    rvsim::RVsim,
    tools::rc_refcell_new,
};

#[repr(C)]
pub struct Rv64emuBridge {
    pub sim: *mut RVsim,
}

unsafe fn cstr_to_str<'a>(ptr: *const c_char) -> &'a str {
    if ptr.is_null() {
        return "";
    }
    CStr::from_ptr(ptr).to_str().unwrap_or("")
}

#[no_mangle]
pub extern "C" fn create_rv64emu(
    isa: *const c_char,
    mmu_type: *const c_char,
    boot_pc: u64,
    memory_size: usize,
    memory_base: usize,
    hartid: usize,
    smode_enable: bool,
    umode_enable: bool,
    _log_en: bool,
) -> *mut Rv64emuBridge {
    let isa_str = unsafe { cstr_to_str(isa) };
    let mmu_str = unsafe { cstr_to_str(mmu_type) };

    let mut config = Config::new();
    if !isa_str.is_empty() {
        config.set_isa(isa_str);
    }
    if !mmu_str.is_empty() {
        config.set_mmu_type(mmu_str);
    }
    if smode_enable {
        config.set_s_mode();
    } else if umode_enable {
        config.set_u_mode();
    }
    config.set_disable_check_tohost(true);
    let config = Rc::new(config);

    let bus = rc_refcell_new(Bus::new());
    let mem = DeviceMemory::new(memory_size);
    bus.borrow_mut().add_device(DeviceType {
        start: memory_base as u64,
        len: mem.size() as u64,
        instance: Box::new(mem),
        name: "RAM",
    });

    let mut core = CpuCoreBuild::new(bus, config)
        .with_boot_pc(boot_pc)
        .with_hart_id(hartid)
        .with_smode(smode_enable)
        .build();
    core.cpu_state = CpuState::Running;
    let hart = rc_refcell_new(core);

    // Note: RVsim::new() binds a TCP listener on 0.0.0.0:rbb_port (rbb_port=0 lets OS pick a free port),
    // which is safe as long as we don't call run_once(). Keep a single RVsim instance here.
    let sim = Box::new(RVsim::new(vec![hart], 0));
    let bridge = Box::new(Rv64emuBridge {
        sim: Box::into_raw(sim),
    });
    Box::into_raw(bridge)
}

#[no_mangle]
pub extern "C" fn destroy_rv64emu(rv64emu: *mut Rv64emuBridge) {
    if rv64emu.is_null() {
        return;
    }
    unsafe {
        let bridge = Box::from_raw(rv64emu);
        if !bridge.sim.is_null() {
            drop(Box::from_raw(bridge.sim));
        }
    }
}

#[no_mangle]
pub extern "C" fn load_file(rv64emu: *mut Rv64emuBridge, file_name: *const c_char) {
    if rv64emu.is_null() || file_name.is_null() {
        return;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    let path = unsafe { cstr_to_str(file_name) };
    sim.load_image(path);
}

#[no_mangle]
pub extern "C" fn step(rv64emu: *mut Rv64emuBridge, steps: u64) {
    if rv64emu.is_null() {
        return;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    sim.harts[0].borrow_mut().execute_as_ref(steps as usize);
}

#[no_mangle]
pub extern "C" fn raise_intr(rv64emu: *mut Rv64emuBridge, irq_num: u64) {
    if rv64emu.is_null() {
        return;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    let mut hart = sim.harts[0].borrow_mut();
    <CpuCore as Difftest>::raise_intr(&mut *hart, irq_num);
}

#[no_mangle]
pub extern "C" fn get_pc(rv64emu: *mut Rv64emuBridge) -> u64 {
    if rv64emu.is_null() {
        return 0;
    }
    let sim = unsafe { &*(*rv64emu).sim };
    let hart = sim.harts[0].borrow();
    <CpuCore as Difftest>::get_pc(&*hart)
}

#[no_mangle]
pub extern "C" fn set_pc(rv64emu: *mut Rv64emuBridge, pc: u64) {
    if rv64emu.is_null() {
        return;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    let mut hart = sim.harts[0].borrow_mut();
    <CpuCore as Difftest>::set_pc(&mut *hart, pc);
}

#[no_mangle]
pub extern "C" fn get_reg(rv64emu: *mut Rv64emuBridge, idx: usize) -> u64 {
    if rv64emu.is_null() {
        return 0;
    }
    let sim = unsafe { &*(*rv64emu).sim };
    let hart = sim.harts[0].borrow();
    <CpuCore as Difftest>::get_reg(&*hart, idx)
}

#[no_mangle]
pub extern "C" fn set_reg(rv64emu: *mut Rv64emuBridge, idx: usize, val: u64) {
    if rv64emu.is_null() {
        return;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    let mut hart = sim.harts[0].borrow_mut();
    <CpuCore as Difftest>::set_reg(&mut *hart, idx, val);
}

#[no_mangle]
pub extern "C" fn get_csr(rv64emu: *mut Rv64emuBridge, addr: u64) -> u64 {
    if rv64emu.is_null() {
        return 0;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    let mut hart = sim.harts[0].borrow_mut();
    <CpuCore as Difftest>::get_csr(&mut *hart, addr)
}

#[no_mangle]
pub extern "C" fn set_csr(rv64emu: *mut Rv64emuBridge, addr: u64, val: u64) {
    if rv64emu.is_null() {
        return;
    }
    let sim = unsafe { &mut *(*rv64emu).sim };
    let mut hart = sim.harts[0].borrow_mut();
    <CpuCore as Difftest>::set_csr(&mut *hart, addr, val);
}
