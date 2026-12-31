# Every product in this folder, one name per line. A product is a folder with a
# product.cmake that calls dandrum_add_product; cmake/DandrumProduct.cmake builds it.
# tests/python/test_demo_inventory.py fails when this list and the folders differ.
set(DANDRUM_PRODUCTS
    # products:begin
    filter
    # products:end
)
foreach(product ${DANDRUM_PRODUCTS})
    include(${CMAKE_CURRENT_LIST_DIR}/${product}/product.cmake)
endforeach()
