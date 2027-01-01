set(NOTE_SCHEDULER_DIR ${CMAKE_CURRENT_SOURCE_DIR}/src/note-scheduler)
set(NOTE_SCHEDULER_LIB ${CMAKE_CURRENT_BINARY_DIR}/rust-products/release/libdandrum_note_scheduler.a)
file(GLOB_RECURSE NOTE_SCHEDULER_SOURCES CONFIGURE_DEPENDS ${NOTE_SCHEDULER_DIR}/src/*.rs)
add_custom_target(dandrum-note-scheduler-rust
    BYPRODUCTS ${NOTE_SCHEDULER_LIB}
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} build --release --locked --manifest-path ${NOTE_SCHEDULER_DIR}/Cargo.toml
    WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR}
    DEPENDS ${NOTE_SCHEDULER_DIR}/Cargo.toml ${NOTE_SCHEDULER_DIR}/Cargo.lock ${NOTE_SCHEDULER_SOURCES}
    COMMENT "Building the note scheduler")
add_library(dandrum_note_scheduler STATIC IMPORTED GLOBAL)
set_target_properties(dandrum_note_scheduler PROPERTIES
    IMPORTED_LOCATION ${NOTE_SCHEDULER_LIB}
    INTERFACE_INCLUDE_DIRECTORIES ${NOTE_SCHEDULER_DIR})
add_dependencies(dandrum_note_scheduler dandrum-note-scheduler-rust)

add_test(NAME note-scheduler-tests
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} test --locked --manifest-path ${NOTE_SCHEDULER_DIR}/Cargo.toml)
add_test(NAME note-scheduler-clippy
    COMMAND ${CMAKE_COMMAND} -E env CARGO_TARGET_DIR=${CMAKE_CURRENT_BINARY_DIR}/rust-products
        ${CARGO_BIN} clippy --locked --manifest-path ${NOTE_SCHEDULER_DIR}/Cargo.toml --all-targets -- -D warnings)
set_tests_properties(note-scheduler-tests note-scheduler-clippy PROPERTIES TIMEOUT 1200)

add_executable(dandrum-note-scheduler-test tests/cpp/NoteSchedulerTest.cpp)
target_link_libraries(dandrum-note-scheduler-test PRIVATE dandrum_note_scheduler ${CMAKE_DL_LIBS} pthread m)
add_test(NAME note-scheduler-bindings COMMAND dandrum-note-scheduler-test)
