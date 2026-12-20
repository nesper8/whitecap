use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/archive/libarchive.h");
    println!("cargo:rerun-if-changed=vendor/libarchive");

    let target = env::var("TARGET").expect("Cargo did not provide TARGET");
    let output = cmake::Config::new("vendor/libarchive")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("ENABLE_TEST", "OFF")
        .define("ENABLE_TAR", "OFF")
        .define("ENABLE_CPIO", "OFF")
        .define("ENABLE_CAT", "OFF")
        .define("ENABLE_UNZIP", "OFF")
        .define("ENABLE_INSTALL", "OFF")
        .define("ENABLE_ACL", "OFF")
        .define("ENABLE_XATTR", "OFF")
        .define("ENABLE_ICONV", "OFF")
        .define("ENABLE_LIBXML2", "OFF")
        .define("ENABLE_BSDXML", "OFF")
        .define("ENABLE_EXPAT", "OFF")
        .define("ENABLE_PCREPOSIX", "OFF")
        .define("ENABLE_PCRE2POSIX", "OFF")
        .define("ENABLE_LIBB2", "OFF")
        .define("ENABLE_LZ4", "OFF")
        .define("ENABLE_LZO", "OFF")
        .define("ENABLE_OPENSSL", "ON")
        .define("ENABLE_ZLIB", "ON")
        .define("ENABLE_BZip2", "ON")
        .define("ENABLE_LZMA", "ON")
        .define("ENABLE_ZSTD", "ON")
        .define("CMAKE_POSITION_INDEPENDENT_CODE", "ON")
        .profile("Release")
        .build_target("archive_static")
        .build();

    println!(
        "cargo:rustc-link-search=native={}",
        output.join("build/libarchive").display()
    );
    println!("cargo:rustc-link-lib=static=archive");

    if target.contains("linux") {
        for library in ["pthread", "z", "bz2", "lzma", "zstd", "crypto"] {
            println!("cargo:rustc-link-lib={library}");
        }
    } else if target.contains("apple") {
        for library in ["z", "bz2", "lzma", "zstd", "crypto"] {
            println!("cargo:rustc-link-lib={library}");
        }
    }

    let mut builder = bindgen::Builder::default()
        .header("src/archive/libarchive.h")
        .clang_arg("-Ivendor/libarchive/libarchive")
        .allowlist_type("archive$")
        .allowlist_type("archive_entry$")
        .derive_debug(true)
        .derive_default(true)
        .layout_tests(false);
    for function in [
        "archive_error_string",
        "archive_read_new",
        "archive_read_free",
        "archive_read_support_filter_all",
        "archive_read_support_format_all",
        "archive_read_add_passphrase",
        "archive_read_open_filename",
        "archive_filter_bytes",
        "archive_read_next_header",
        "archive_read_data_skip",
        "archive_read_data",
        "archive_read_extract2",
        "archive_write_disk_new",
        "archive_write_disk_set_options",
        "archive_write_new",
        "archive_write_free",
        "archive_write_set_format_zip",
        "archive_write_set_format_7zip",
        "archive_write_set_format_pax",
        "archive_write_add_filter_none",
        "archive_write_add_filter_gzip",
        "archive_write_add_filter_bzip2",
        "archive_write_add_filter_xz",
        "archive_write_add_filter_zstd",
        "archive_write_open_filename",
        "archive_write_header",
        "archive_write_data",
        "archive_write_finish_entry",
        "archive_write_close",
        "archive_entry_new",
        "archive_entry_free",
        "archive_entry_pathname",
        "archive_entry_pathname_utf8",
        "archive_entry_filetype",
        "archive_entry_size",
        "archive_entry_mtime",
        "archive_entry_mtime_is_set",
        "archive_entry_is_encrypted",
        "archive_entry_set_pathname_utf8",
        "archive_entry_set_filetype",
        "archive_entry_set_perm",
        "archive_entry_set_size",
    ] {
        builder = builder.allowlist_function(function);
    }
    let bindings = builder
        .generate()
        .expect("Unable to generate libarchive bindings");

    let output_file = PathBuf::from(env::var("OUT_DIR").expect("Cargo did not provide OUT_DIR"))
        .join("libarchive_bindings.rs");
    bindings
        .write_to_file(output_file)
        .expect("Unable to write libarchive bindings");
}
