// Class StreamlineBlueprint.StreamlineLibrary
// Size: 0x28 (Inherited: 0x28)
struct UStreamlineLibrary : UBlueprintFunctionLibrary {

	enum class UStreamlineFeatureSupport QueryStreamlineFeatureSupport(enum class UStreamlineFeature Feature); // Function StreamlineBlueprint.StreamlineLibrary.QueryStreamlineFeatureSupport // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc720
	bool IsStreamlineFeatureSupported(enum class UStreamlineFeature Feature); // Function StreamlineBlueprint.StreamlineLibrary.IsStreamlineFeatureSupported // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc640
	struct FStreamlineFeatureRequirements GetStreamlineFeatureInformation(enum class UStreamlineFeature Feature); // Function StreamlineBlueprint.StreamlineLibrary.GetStreamlineFeatureInformation // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc440
	void BreakStreamlineFeatureRequirements(enum class UStreamlineFeatureRequirementsFlags Requirements, bool& D3D11Supported, bool& D3D12Supported, bool& VulkanSupported, bool& VSyncOffRequired, bool& HardwareSchedulingRequired); // Function StreamlineBlueprint.StreamlineLibrary.BreakStreamlineFeatureRequirements // (Final|RequiredAPI|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x25bbff0
};

// Class StreamlineBlueprint.StreamlineLibraryDLSSG
// Size: 0x28 (Inherited: 0x28)
struct UStreamlineLibraryDLSSG : UBlueprintFunctionLibrary {

	void SetDLSSGMode(enum class UStreamlineDLSSGMode DLSSGMode); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.SetDLSSGMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable) // @ game+0x25bc7c0
	void ReleaseDLSSGResources(); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.ReleaseDLSSGResources // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable) // @ game+0x25bc7a0
	enum class UStreamlineFeatureSupport QueryDLSSGSupport(); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.QueryDLSSGSupport // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc6c0
	bool IsDLSSGSupported(); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.IsDLSSGSupported // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc5e0
	bool IsDLSSGModeSupported(enum class UStreamlineDLSSGMode DLSSGMode); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.IsDLSSGModeSupported // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc560
	struct TArray<enum class UStreamlineDLSSGMode> GetSupportedDLSSGModes(); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.GetSupportedDLSSGModes // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc4e0
	enum class UStreamlineDLSSGMode GetDLSSGMode(); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.GetDLSSGMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc2f0
	void GetDLSSGFrameTiming(float& FrameRateInHertz, int32_t& FramesPresented); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.GetDLSSGFrameTiming // (Final|RequiredAPI|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x25bc210
	enum class UStreamlineDLSSGMode GetDefaultDLSSGMode(); // Function StreamlineBlueprint.StreamlineLibraryDLSSG.GetDefaultDLSSGMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc320
};

// Class StreamlineBlueprint.StreamlineLibraryReflex
// Size: 0x28 (Inherited: 0x28)
struct UStreamlineLibraryReflex : UBlueprintFunctionLibrary {

	void SetReflexMode(enum class UStreamlineReflexMode Mode); // Function StreamlineBlueprint.StreamlineLibraryReflex.SetReflexMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable) // @ game+0x25bc830
	enum class UStreamlineFeatureSupport QueryReflexSupport(); // Function StreamlineBlueprint.StreamlineLibraryReflex.QueryReflexSupport // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc6f0
	bool IsReflexSupported(); // Function StreamlineBlueprint.StreamlineLibraryReflex.IsReflexSupported // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc610
	float GetRenderLatencyInMs(); // Function StreamlineBlueprint.StreamlineLibraryReflex.GetRenderLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc410
	enum class UStreamlineReflexMode GetReflexMode(); // Function StreamlineBlueprint.StreamlineLibraryReflex.GetReflexMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc3e0
	float GetGameToRenderLatencyInMs(); // Function StreamlineBlueprint.StreamlineLibraryReflex.GetGameToRenderLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc3b0
	float GetGameLatencyInMs(); // Function StreamlineBlueprint.StreamlineLibraryReflex.GetGameLatencyInMs // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc380
	enum class UStreamlineReflexMode GetDefaultReflexMode(); // Function StreamlineBlueprint.StreamlineLibraryReflex.GetDefaultReflexMode // (Final|RequiredAPI|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x25bc350
};

