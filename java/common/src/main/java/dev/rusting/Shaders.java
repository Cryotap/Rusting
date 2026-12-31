package dev.rusting;

/** Switches Iris shaders through its public API, when Iris is installed. */
final class Shaders {
    private static final String API = "net.irisshaders.iris.api.v0.IrisApi";

    /** 0 off, 1 on, 2 not available. */
    static int state() {
        try {
            Object config = config();
            return (boolean) type(API + "Config").getMethod("areShadersEnabled").invoke(config) ? 1 : 0;
        } catch (ReflectiveOperationException e) {
            return 2;
        }
    }

    static void toggle() {
        int now = state();
        if (now == 2) {
            return;
        }
        try {
            type(API + "Config").getMethod("setShadersEnabledAndApply", boolean.class).invoke(config(), now == 0);
        } catch (ReflectiveOperationException e) {
            // leave shaders as they were
        }
    }

    private static Object config() throws ReflectiveOperationException {
        Class<?> api = type(API);
        return api.getMethod("getConfig").invoke(api.getMethod("getInstance").invoke(null));
    }

    private static Class<?> type(String name) throws ClassNotFoundException {
        return Class.forName(name, true, Shaders.class.getClassLoader());
    }
}
