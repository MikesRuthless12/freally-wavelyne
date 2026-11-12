//! `FXRK` — the three effects racks: each hosted device's type id, its controls and its own
//! data (TASK-671). ⚠ A hosted device's data is bounded by the same 64 KiB as this whole blob.

super::reserved_section!(Rack, "The effects racks (TASK-671).");
