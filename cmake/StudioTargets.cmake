# The studio host: an app that opens a folder of patches, a script and pages, and builds nothing in it.
# Its pages and script are served by the Node package web/studio-runtime, installed with
#   npm ci --prefix web/studio-runtime

if(DANDRUM_NODE_EXECUTABLE AND NOT DANDRUM_NATIVE_ONLY)
    # Shows a page in a real web view and prints its text, for the tests of what a person would see.
    add_executable(dandrum-studio-page-viewer tests/cpp/StudioPageViewer.cpp)
    target_compile_definitions(dandrum-studio-page-viewer PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=1)
    _dandrum_product_web_view_program(dandrum-studio-page-viewer)
    add_test(NAME studio-runtime
        COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${CMAKE_CURRENT_SOURCE_DIR}/web/studio-runtime/tests/server.test.mjs)
    set_tests_properties(studio-runtime PROPERTIES LABELS "runtime" TIMEOUT 120 RUN_SERIAL TRUE ENVIRONMENT
        "DANDRUM_STUDIO_PAGE_VIEWER=$<TARGET_FILE:dandrum-studio-page-viewer>;NO_AT_BRIDGE=1")
endif()
