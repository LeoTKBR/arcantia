// Class XeLLBlueprint.XeLLBlueprintLibrary
// Size: 0x28 (Inherited: 0x28)
struct UXeLLBlueprintLibrary : UBlueprintFunctionLibrary {

	void SetXeLLMode(enum class EXeLLMode Mode); // Function XeLLBlueprint.XeLLBlueprintLibrary.SetXeLLMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable) // @ game+0x2492390
	void SetFlashIndicatorEnabled(bool bEnabled); // Function XeLLBlueprint.XeLLBlueprintLibrary.SetFlashIndicatorEnabled // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable) // @ game+0x2492310
	bool IsXeLLSupported(); // Function XeLLBlueprint.XeLLBlueprintLibrary.IsXeLLSupported // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x24922e0
	enum class EXeLLMode GetXeLLMode(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetXeLLMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x24922b0
	struct TArray<enum class EXeLLMode> GetSupportedXeLLModes(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetSupportedXeLLModes // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x2492230
	float GetSimulationLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetSimulationLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x2492200
	float GetRenderSubmitLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetRenderSubmitLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x24921d0
	float GetRenderLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetRenderLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x24921a0
	float GetPresentLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetPresentLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x2492170
	bool GetLatencyMarkEnabled(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetLatencyMarkEnabled // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x2492140
	float GetInputLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetInputLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x2492110
	float GetGameToRenderLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetGameToRenderLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x24920e0
	float GetGameLatencyInMs(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetGameLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x24920b0
	bool GetFlashIndicatorEnabled(); // Function XeLLBlueprint.XeLLBlueprintLibrary.GetFlashIndicatorEnabled // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x2492080
};

