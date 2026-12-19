//! The call into OR-tools: the encoded model and parameters go to CP-SAT's C entry point,
//! `SolveCpModelWithParameters` (in `libortools`, declared in `ortools/sat/c_api/cp_solver_c.h`),
//! and the encoded response comes back. Built only with the `cpsat` feature, which links the
//! library (build.rs).

use crate::proto::{CpModelProto, CpSolverResponse, SatParameters};
use prost::Message;
use std::ffi::{c_int, c_void};

unsafe extern "C" {
    fn SolveCpModelWithParameters(creq: *const c_void, creq_len: c_int, cparams: *const c_void, cparams_len: c_int, cres: *mut *mut c_void, cres_len: *mut c_int);
    /// The response buffer is the C library's `malloc`; it is released with its `free`.
    fn free(p: *mut c_void);
}

/// How the solver searches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Search {
    /// The limit in the solver's DETERMINISTIC time (roughly seconds of work on a typical
    /// machine, but counted, not clocked: the same seed gives the same answer anywhere).
    pub work: f64,
    pub seed: i32,
    pub workers: i32,
    pub presolve: bool,
}

impl Search {
    fn params(&self) -> SatParameters {
        SatParameters {
            random_seed: Some(self.seed),
            log_search_progress: Some(false),
            max_deterministic_time: Some(self.work),
            cp_model_presolve: Some(self.presolve),
            // Several workers stay deterministic only when their searches are interleaved.
            interleave_search: Some(self.workers > 1),
            num_workers: Some(self.workers.max(1)),
        }
    }
}

/// Solve `model` under `search`.
pub(crate) fn solve(model: &CpModelProto, search: &Search) -> CpSolverResponse {
    let (req, params) = (model.encode_to_vec(), search.params().encode_to_vec());
    let mut res: *mut c_void = std::ptr::null_mut();
    let mut len: c_int = 0;
    // SAFETY: both buffers outlive the call; the library writes a malloc'd buffer of `len` bytes
    // to `res`, which is read once and freed here.
    let bytes = unsafe {
        SolveCpModelWithParameters(req.as_ptr().cast(), req.len() as c_int, params.as_ptr().cast(), params.len() as c_int, &mut res, &mut len);
        if res.is_null() {
            return CpSolverResponse::default();
        }
        let bytes = std::slice::from_raw_parts(res as *const u8, len.max(0) as usize).to_vec();
        free(res);
        bytes
    };
    CpSolverResponse::decode(bytes.as_slice()).expect("CP-SAT answers with a CpSolverResponse")
}
