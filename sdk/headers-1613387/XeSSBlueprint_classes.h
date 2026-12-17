// Class XeSSBlueprint.XeSSBlueprintLibrary
// Size: 0x28 (Inherited: 0x28)
struct UXeSSBlueprintLibrary : UBlueprintFunctionLibrary {

	void SetXeSSQualityMode(enum class EXeSSQualityMode QualityMode); // Function XeSSBlueprint.XeSSBlueprintLibrary.SetXeSSQualityMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable) // @ game+0x248f7f0
	bool IsXeSSSupported(); // Function XeSSBlueprint.XeSSBlueprintLibrary.IsXeSSSupported // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x248f7c0
	bool GetXeSSQualityModeInformation(enum class EXeSSQualityMode QualityMode, float& ScreenPercentage); // Function XeSSBlueprint.XeSSBlueprintLibrary.GetXeSSQualityModeInformation // (Final|RequiredAPI|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x248f6e0
	enum class EXeSSQualityMode GetXeSSQualityMode(); // Function XeSSBlueprint.XeSSBlueprintLibrary.GetXeSSQualityMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x248f6b0
	struct TArray<enum class EXeSSQualityMode> GetSupportedXeSSQualityModes(); // Function XeSSBlueprint.XeSSBlueprintLibrary.GetSupportedXeSSQualityModes // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x248f630
	enum class EXeSSQualityMode GetDefaultXeSSQualityMode(struct FIntPoint ScreenResolution); // Function XeSSBlueprint.XeSSBlueprintLibrary.GetDefaultXeSSQualityMode // (Final|RequiredAPI|Native|Static|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x248f5b0
};

