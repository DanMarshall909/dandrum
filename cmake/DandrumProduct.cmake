# Turns a short declaration into a plugin of its own. A product is a patch and a
# title: the processor, the editor, the plugin formats and the state saved with a
# host's project are the Patch Player's (cmake/PatchPlayerTargets.cmake).
#
#   dandrum_add_product(NAME filter KIND effect
#       TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml SCREEN screen)
#
# NAME         lower-case words joined by hyphens; the folder under products/
# KIND         instrument or effect
# TITLE        the name a host shows
# PLUGIN_CODE  four characters, the first upper case, unlike every other plugin's
# PATCH        the patch file, relative to the product's folder
# SCREEN       optional: the folder of the product's page, relative to the product's folder. Its built files
#              (dist/) and product details (public/product.js) are embedded and shown in a web view. A build
#              without browser support (DANDRUM_NATIVE_ONLY) shows the Patch Player's knobs in its place.
set(DANDRUM_PRODUCT_TARGET_PREFIX dandrum-product-)
set(DANDRUM_PRODUCT_KINDS instrument effect)
set(DANDRUM_PRODUCT_ENTRY ${CMAKE_CURRENT_LIST_DIR}/../src/patch-player/ProductEntry.cpp)
set(DANDRUM_PRODUCT_HOST_CHECKS ${CMAKE_CURRENT_LIST_DIR}/../tests/cpp)
set(DANDRUM_PRODUCT_PATCH_FILE patch.yaml) # ProductEntry.cpp reads the symbol JUCE makes of this name
set(DANDRUM_PRODUCT_SCREEN_EDITOR ${CMAKE_CURRENT_LIST_DIR}/../src/patch-player/ProductScreenEditor.cpp)
# What a web view is given of a page: its built files, and the details the scaffold generates for the product.
set(DANDRUM_PRODUCT_PAGE_FILES dist/index.html dist/app.js dist/app.css public/product.js)
set(DANDRUM_PRODUCT_PAGE_TESTS tests/product-screen.test.mjs tests/page.test.mjs)
# Every plugin code the build files give a plugin by name; products add theirs.
file(GLOB dandrum_build_files ${CMAKE_CURRENT_LIST_DIR}/../CMakeLists.txt ${CMAKE_CURRENT_LIST_DIR}/*.cmake)
list(REMOVE_ITEM dandrum_build_files ${CMAKE_CURRENT_LIST_FILE}) # this file names codes only as examples
set(dandrum_declared_codes)
foreach(build_file ${dandrum_build_files})
    file(READ ${build_file} build_text)
    string(REGEX MATCHALL "PLUGIN_CODE[ \t\r\n]+[A-Za-z0-9]+" codes "${build_text}")
    list(TRANSFORM codes REPLACE "PLUGIN_CODE[ \t\r\n]+" "")
    list(APPEND dandrum_declared_codes ${codes})
endforeach()
set_property(GLOBAL PROPERTY DANDRUM_PRODUCT_CODES ${dandrum_declared_codes})

function(dandrum_add_product)
    cmake_parse_arguments(PRODUCT "" "NAME;KIND;TITLE;PLUGIN_CODE;PATCH;SCREEN" "" ${ARGN})
    foreach(argument NAME KIND TITLE PLUGIN_CODE PATCH)
        if(NOT PRODUCT_${argument})
            message(FATAL_ERROR "dandrum_add_product: ${argument} is required")
        endif()
    endforeach()
    if(PRODUCT_UNPARSED_ARGUMENTS)
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): unknown arguments ${PRODUCT_UNPARSED_ARGUMENTS}")
    endif()
    if(NOT PRODUCT_NAME MATCHES "^[a-z][a-z0-9]*(-[a-z0-9]+)*$")
        message(FATAL_ERROR
            "dandrum_add_product: NAME '${PRODUCT_NAME}' must be lower-case words joined by hyphens, such as bright-keys")
    endif()
    if(NOT PRODUCT_KIND IN_LIST DANDRUM_PRODUCT_KINDS)
        message(FATAL_ERROR
            "dandrum_add_product(${PRODUCT_NAME}): KIND '${PRODUCT_KIND}' must be one of: ${DANDRUM_PRODUCT_KINDS}")
    endif()
    if(NOT PRODUCT_PLUGIN_CODE MATCHES "^[A-Z][A-Za-z0-9][A-Za-z0-9][A-Za-z0-9]$")
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): PLUGIN_CODE '${PRODUCT_PLUGIN_CODE}' must be four "
            "letters or digits starting with an upper-case letter, such as Dflt")
    endif()
    get_property(codes GLOBAL PROPERTY DANDRUM_PRODUCT_CODES)
    if(PRODUCT_PLUGIN_CODE IN_LIST codes)
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): PLUGIN_CODE '${PRODUCT_PLUGIN_CODE}' is already "
            "used by another plugin; a host would confuse the two. Choose another.")
    endif()
    set_property(GLOBAL APPEND PROPERTY DANDRUM_PRODUCT_CODES ${PRODUCT_PLUGIN_CODE})
    get_filename_component(patch "${PRODUCT_PATCH}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_LIST_DIR}")
    if(NOT EXISTS "${patch}")
        message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): PATCH ${patch} does not exist")
    endif()

    set(page_files)
    if(PRODUCT_SCREEN)
        foreach(file ${DANDRUM_PRODUCT_PAGE_FILES})
            get_filename_component(page_file "${PRODUCT_SCREEN}/${file}" ABSOLUTE BASE_DIR "${CMAKE_CURRENT_LIST_DIR}")
            if(NOT EXISTS "${page_file}")
                message(FATAL_ERROR "dandrum_add_product(${PRODUCT_NAME}): SCREEN ${PRODUCT_SCREEN} has no ${file}. "
                    "Run: ./scaffold regenerate ${PRODUCT_NAME} && npm ci --prefix products/${PRODUCT_NAME}/${PRODUCT_SCREEN} "
                    "&& npm run build --prefix products/${PRODUCT_NAME}/${PRODUCT_SCREEN}")
            endif()
            list(APPEND page_files "${page_file}")
        endforeach()
    endif()
    # A product shows its page where the build has a web view, and the Patch Player's knobs where it has none.
    set(shows_page FALSE)
    if(PRODUCT_SCREEN AND DANDRUM_BROWSER_ENABLED)
        set(shows_page TRUE)
    endif()

    set(target ${DANDRUM_PRODUCT_TARGET_PREFIX}${PRODUCT_NAME})
    if(PRODUCT_KIND STREQUAL "instrument")
        set(is_synth TRUE)
    else()
        set(is_synth FALSE)
    endif()
    juce_add_plugin(${target}
        COMPANY_NAME Dandrum
        PLUGIN_MANUFACTURER_CODE Dndr
        PLUGIN_CODE ${PRODUCT_PLUGIN_CODE}
        FORMATS AU VST3 Standalone
        IS_SYNTH ${is_synth}
        NEEDS_MIDI_INPUT TRUE
        NEEDS_MIDI_OUTPUT TRUE
        NEEDS_WEBVIEW2 ${shows_page}
        NEEDS_WEB_BROWSER ${shows_page}
        PRODUCT_NAME "${PRODUCT_TITLE}")
    # One header name and one symbol for every product, each in its own library,
    # so that the entry point is the same source for all of them. JUCE names the
    # symbol after the file, so the patch is embedded under one name whatever its own.
    set(embedded "${CMAKE_CURRENT_BINARY_DIR}/products/${PRODUCT_NAME}/${DANDRUM_PRODUCT_PATCH_FILE}")
    configure_file("${patch}" "${embedded}" COPYONLY)
    juce_add_binary_data(${target}-patch
        NAMESPACE DandrumProductPatch
        HEADER_NAME DandrumProductPatch.h
        SOURCES "${embedded}")
    set_target_properties(${target}-patch PROPERTIES POSITION_INDEPENDENT_CODE ON)
    if(shows_page)
        dandrum_configure_patch_player(${target} BROWSER)
        juce_add_binary_data(${target}-screen
            NAMESPACE DandrumProductScreen
            HEADER_NAME DandrumProductScreen.h
            SOURCES ${page_files})
        set_target_properties(${target}-screen PROPERTIES POSITION_INDEPENDENT_CODE ON)
        target_sources(${target} PRIVATE ${DANDRUM_PRODUCT_SCREEN_EDITOR})
        # The product's own generated bindings, which the editor passes its page's calls through.
        target_include_directories(${target} PRIVATE "${CMAKE_CURRENT_LIST_DIR}/generated")
        target_compile_definitions(${target} PRIVATE DANDRUM_PRODUCT_SCREEN=1 JUCE_USE_WIN_WEBVIEW2=1)
        target_link_libraries(${target} PRIVATE ${target}-screen juce::juce_gui_extra)
        if(CMAKE_SYSTEM_NAME STREQUAL "Linux" AND TARGET dandrum-plugin)
            # Every target with a web view makes the same browser helper in one folder. Each waits for the
            # first, so that a parallel build cannot write it twice at once.
            add_dependencies(${target} dandrum-plugin)
        endif()
    else()
        dandrum_configure_patch_player(${target})
    endif()
    target_sources(${target} PRIVATE ${DANDRUM_PRODUCT_ENTRY})
    target_link_libraries(${target} PRIVATE ${target}-patch)
    if(shows_page)
        # The page in a real web view: the product's own editor, driven as a person drives it. It needs a display
        # and is skipped where there is none.
        add_executable(${target}-webview-test ${DANDRUM_PRODUCT_HOST_CHECKS}/ProductWebViewTest.cpp)
        target_include_directories(${target}-webview-test PRIVATE src/patch-player src/juce-plugin src/juce-wrapper
            src/juce-web src/juce-web/generated)
        target_compile_definitions(${target}-webview-test PRIVATE JUCE_USE_CURL=0 JUCE_WEB_BROWSER=1
            DANDRUM_PRODUCT_TITLE="${PRODUCT_TITLE}" DANDRUM_PRODUCT_KIND="${PRODUCT_KIND}")
        target_link_libraries(${target}-webview-test PRIVATE ${target} juce::juce_audio_utils juce::juce_gui_extra)
        if(CMAKE_SYSTEM_NAME STREQUAL "Linux")
            # The web view's own packages and helper program on Linux, which JUCE gives a plugin or an app and
            # not a plain program.
            target_link_libraries(${target}-webview-test PRIVATE juce::pkgconfig_JUCE_BROWSER_LINUX_DEPS)
            juce_link_with_embedded_linux_subprocess(${target}-webview-test)
        endif()
        add_test(NAME product-${PRODUCT_NAME}-webview COMMAND ${target}-webview-test)
        set_tests_properties(product-${PRODUCT_NAME}-webview PROPERTIES
            LABELS "runtime" SKIP_RETURN_CODE 77 TIMEOUT 60 RUN_SERIAL TRUE ENVIRONMENT "NO_AT_BRIDGE=1")
    endif()
    if(PRODUCT_SCREEN AND DANDRUM_NODE_EXECUTABLE)
        # The page's own tests: what it does, and what its built files show in a simulated browser.
        set(page_tests ${DANDRUM_PRODUCT_PAGE_TESTS})
        list(TRANSFORM page_tests PREPEND "${CMAKE_CURRENT_LIST_DIR}/${PRODUCT_SCREEN}/")
        add_test(NAME product-${PRODUCT_NAME}-screen COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${page_tests})
        set_tests_properties(product-${PRODUCT_NAME}-screen PROPERTIES TIMEOUT 120)
        set_property(GLOBAL APPEND PROPERTY DANDRUM_PRODUCT_PAGES "products/${PRODUCT_NAME}/${PRODUCT_SCREEN}")
    endif()
    set_property(GLOBAL PROPERTY DANDRUM_PRODUCT_TITLE_${PRODUCT_NAME} "${PRODUCT_TITLE}")
    set_property(GLOBAL APPEND PROPERTY DANDRUM_PRODUCT_TARGETS ${target})
endfunction()

# Registers products/<NAME>/tests/HostTest.cpp as the CTest check product-<NAME>-vst3.
# The test loads the product's built VST3 as a host does. It reads the product's
# title as DANDRUM_PRODUCT_TITLE and uses tests/cpp/ProductHostChecks.h.
function(dandrum_add_product_host_test)
    cmake_parse_arguments(TEST "" "NAME" "" ${ARGN})
    set(target ${DANDRUM_PRODUCT_TARGET_PREFIX}${TEST_NAME})
    set(source ${CMAKE_CURRENT_LIST_DIR}/tests/HostTest.cpp)
    if(NOT TARGET ${target} OR NOT EXISTS ${source})
        message(FATAL_ERROR
            "dandrum_add_product_host_test(${TEST_NAME}): needs the product ${TEST_NAME} and its tests/HostTest.cpp")
    endif()
    get_property(title GLOBAL PROPERTY DANDRUM_PRODUCT_TITLE_${TEST_NAME})
    add_executable(${target}-host-test ${source})
    dandrum_configure_product_host_test(${target}-host-test)
    target_compile_definitions(${target}-host-test PRIVATE DANDRUM_PRODUCT_TITLE="${title}")
    add_dependencies(${target}-host-test ${target}_VST3)
    get_target_property(bundle ${target}_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
    add_test(NAME product-${TEST_NAME}-vst3 COMMAND ${target}-host-test "${bundle}")
    set_tests_properties(product-${TEST_NAME}-vst3 PROPERTIES TIMEOUT 120)
endfunction()

function(dandrum_configure_product_host_test target)
    target_include_directories(${target} PRIVATE ${DANDRUM_PRODUCT_HOST_CHECKS})
    target_compile_definitions(${target} PRIVATE JUCE_PLUGINHOST_VST3=1 JUCE_USE_CURL=0 JUCE_WEB_BROWSER=0)
    target_link_libraries(${target} PRIVATE juce::juce_audio_utils)
endfunction()

# Registers the CTest check products-told-apart: a host must be able to tell every
# product from every other and from each plugin in OTHERS. Call it once, after
# every product is declared.
function(dandrum_add_products_told_apart_test)
    cmake_parse_arguments(APART "" "" "OTHERS" ${ARGN})
    get_property(products GLOBAL PROPERTY DANDRUM_PRODUCT_TARGETS)
    add_executable(dandrum-products-told-apart-test ${DANDRUM_PRODUCT_HOST_CHECKS}/ProductsToldApartTest.cpp)
    dandrum_configure_product_host_test(dandrum-products-told-apart-test)
    set(bundles)
    foreach(plugin ${products} ${APART_OTHERS})
        add_dependencies(dandrum-products-told-apart-test ${plugin}_VST3)
        get_target_property(bundle ${plugin}_VST3 JUCE_PLUGIN_ARTEFACT_FILE)
        list(APPEND bundles "${bundle}")
    endforeach()
    add_test(NAME products-told-apart COMMAND dandrum-products-told-apart-test ${bundles})
    set_tests_properties(products-told-apart PROPERTIES TIMEOUT 120)
endfunction()

# Registers the CTest check product-screen-calls: the starter instrument's generated page client plays its own
# patch through the generated dispatch, with tests/cpp/ProductScreenHost.cpp standing where the web view stands.
function(dandrum_add_product_screen_calls_test)
    if(NOT DANDRUM_NODE_EXECUTABLE)
        return()
    endif()
    set(product ${CMAKE_CURRENT_SOURCE_DIR}/products/starter-instrument)
    add_executable(dandrum-product-screen-host ${DANDRUM_PRODUCT_HOST_CHECKS}/ProductScreenHost.cpp)
    dandrum_configure_patch_player(dandrum-product-screen-host)
    target_include_directories(dandrum-product-screen-host PRIVATE ${product}/generated)
    get_property(title GLOBAL PROPERTY DANDRUM_PRODUCT_TITLE_starter-instrument)
    add_test(NAME product-screen-calls
        COMMAND ${DANDRUM_NODE_EXECUTABLE} --test ${CMAKE_CURRENT_SOURCE_DIR}/tests/js/ProductScreenTest.mjs)
    set_tests_properties(product-screen-calls PROPERTIES TIMEOUT 120 ENVIRONMENT
        "DANDRUM_PRODUCT_SCREEN_HOST=$<TARGET_FILE:dandrum-product-screen-host>;DANDRUM_PRODUCT_TITLE=${title};DANDRUM_PRODUCT_PATCH=${product}/patch.yaml")
endfunction()

# Registers the CTest check page-builds-current: the built files of every product's page, and of each page in
# OTHERS, were made from the sources present. Call it once, after every product is declared.
function(dandrum_add_page_builds_current_test)
    cmake_parse_arguments(PAGES "" "" "OTHERS" ${ARGN})
    if(NOT DANDRUM_NODE_EXECUTABLE)
        return()
    endif()
    get_property(pages GLOBAL PROPERTY DANDRUM_PRODUCT_PAGES)
    add_test(NAME page-builds-current
        COMMAND ${DANDRUM_NODE_EXECUTABLE} scripts/page-source-hash.mjs --check ${pages} ${PAGES_OTHERS}
        WORKING_DIRECTORY ${CMAKE_CURRENT_SOURCE_DIR})
endfunction()
