// Minimal, self-contained DB utilities moved out of the main crate.
mod insert;
mod migrations;
mod models;
mod queries;
mod sorting;

pub use insert::{insert_stamp, insert_stamp_from_struct};
pub use migrations::{init_db, migrate_fix_block_metadata, migrate_stamps_table};
pub use models::{StampCountrySeriesRow, StampInsert, StampStub};
pub use queries::{get_all_series, get_stamps_by_country_series, get_stamps_by_series};
pub use sorting::sort_stampstubs_inplace;
