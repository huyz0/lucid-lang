package cases;

/** The model names a field that does not exist. */
// host: Missing
class Missing {
    int limit;

    // expect: unsupported the type has no field limits
    void keep() {}
}
