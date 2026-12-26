// .NET looks for this class by its name and calls it when the library is loaded.
namespace System.Runtime.InteropServices.JavaScript;

static class __GeneratedInitializer
{
    static bool done;

    static void __Register_()
    {
        if (done)
            return;
        done = true;
        const string bridge = "[RealEngine]RealEngine.Internal.Bridge:";
        var number = JSMarshalerType.Int32;
        JSFunctionBinding.BindManagedFunction(bridge + "Enter", 1, [number, JSMarshalerType.Double, number, number]);
        JSFunctionBinding.BindManagedFunction(bridge + "Room", 1, [number, number]);
        JSFunctionBinding.BindManagedFunction(bridge + "Said", 1, [number]);
    }
}
