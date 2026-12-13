#[allow(unused_imports)]
use super::*;

mod colnect_queue;
mod image_ops;
mod left_crud;
mod match_ops;
mod queries;
mod stamp_style;

pub(super) use colnect_queue::{
    add_colnect_stamp_to_stamps, delete_colnect_candidate, restore_colnect_candidate_to_queue,
    undo_colnect_delete,
};
pub(super) use image_ops::{
    poll_image_upload_status, upload_left_image_async_aware, upload_right_image_async_aware,
};
#[cfg(test)]
use image_ops::{upload_left_image, upload_right_image};
pub(super) use left_crud::{add_left_stamp, delete_left_stamp, save_left_stamp};
pub(super) use match_ops::{
    apply_matches, clear_left_colnect_link, mark_colnect_candidate_processed,
    sync_processed_colnect_candidates,
};
pub(super) use queries::{
    load_left_stamp_by_rowid, load_left_stamps, load_right_candidate_by_colnect_id,
    load_right_candidates,
};
pub(super) use stamp_style::{save_stamp_field_visibility, save_stamp_native_style};

#[cfg(test)]
mod stamp_style_tests;
