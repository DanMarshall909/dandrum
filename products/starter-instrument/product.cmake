# The instrument a new product starts from: a sine wave with an envelope.
dandrum_add_product(NAME starter-instrument KIND instrument
    TITLE "Dandrum Starter Instrument" PLUGIN_CODE Dsti PATCH patch.yaml)
dandrum_add_product_host_test(NAME starter-instrument)
