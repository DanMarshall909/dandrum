# Turns a short declaration into a plugin of its own. A product is a patch and a
# title: the processor, the editor, the plugin formats and the state saved with a
# host's project are the Patch Player's (cmake/PatchPlayerTargets.cmake).
#
#   dandrum_add_product(NAME filter KIND effect
#       TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml)
#
# NAME         lower-case words joined by hyphens; the folder under products/
# KIND         instrument or effect
# TITLE        the name a host shows
# PLUGIN_CODE  four characters, the first upper case, unlike every other plugin's
# PATCH        the patch file, relative to the product's folder
set(DANDRUM_PRODUCT_TARGET_PREFIX dandrum-product-)
set(DANDRUM_PRODUCT_KINDS instrument effect)
set(DANDRUM_PRODUCT_ENTRY ${CMAKE_CURRENT_LIST_DIR}/../src/patch-player/ProductEntry.cpp)
set(DANDRUM_PRODUCT_HOST_CHECKS ${CMAKE_CURRENT_LIST_DIR}/../tests/cpp)
set(DANDRUM_PRODUCT_PATCH_FILE patch.yaml) # ProductEntry.cpp reads the symbol JUCE makes of this name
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
    cmake_parse_arguments(PRODUCT "" "NAME;KIND;TITLE;PLUGIN_CODE;PATCH" "" ${ARGN})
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
    dandrum_configure_patch_player(${target})
    target_sources(${target} PRIVATE ${DANDRUM_PRODUCT_ENTRY})
    target_link_libraries(${target} PRIVATE ${target}-patch)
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
