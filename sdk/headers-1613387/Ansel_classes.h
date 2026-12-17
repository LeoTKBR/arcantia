// Class Ansel.AnselFunctionLibrary
// Size: 0x28 (Inherited: 0x28)
struct UAnselFunctionLibrary : UBlueprintFunctionLibrary {

	void StopSession(struct UObject* WorldContextObject); // Function Ansel.AnselFunctionLibrary.StopSession // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d8e0
	void StartSession(struct UObject* WorldContextObject); // Function Ansel.AnselFunctionLibrary.StartSession // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d860
	void SetUIControlVisibility(struct UObject* WorldContextObject, enum class EUIControlEffectTarget UIControlTarget, bool bIsVisible); // Function Ansel.AnselFunctionLibrary.SetUIControlVisibility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d760
	void SetSettleFrames(int32_t NumSettleFrames); // Function Ansel.AnselFunctionLibrary.SetSettleFrames // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d6e0
	void SetIsPhotographyAllowed(bool bIsPhotographyAllowed); // Function Ansel.AnselFunctionLibrary.SetIsPhotographyAllowed // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d660
	void SetCameraMovementSpeed(float TranslationSpeed); // Function Ansel.AnselFunctionLibrary.SetCameraMovementSpeed // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d5f0
	void SetCameraConstraintDistance(float MaxCameraDistance); // Function Ansel.AnselFunctionLibrary.SetCameraConstraintDistance // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d580
	void SetCameraConstraintCameraSize(float CameraSize); // Function Ansel.AnselFunctionLibrary.SetCameraConstraintCameraSize // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d510
	void SetAutoPostprocess(bool bShouldAutoPostprocess); // Function Ansel.AnselFunctionLibrary.SetAutoPostprocess // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d490
	void SetAutoPause(bool bShouldAutoPause); // Function Ansel.AnselFunctionLibrary.SetAutoPause // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d410
	bool IsPhotographyAvailable(); // Function Ansel.AnselFunctionLibrary.IsPhotographyAvailable // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d3e0
	bool IsPhotographyAllowed(); // Function Ansel.AnselFunctionLibrary.IsPhotographyAllowed // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x208d3b0
	void ConstrainCameraByGeometry(struct UObject* WorldContextObject, struct FVector NewCameraLocation, struct FVector PreviousCameraLocation, struct FVector OriginalCameraLocation, struct FVector& OutCameraLocation); // Function Ansel.AnselFunctionLibrary.ConstrainCameraByGeometry // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x208d1f0
	void ConstrainCameraByDistance(struct UObject* WorldContextObject, struct FVector NewCameraLocation, struct FVector PreviousCameraLocation, struct FVector OriginalCameraLocation, struct FVector& OutCameraLocation, float MaxDistance); // Function Ansel.AnselFunctionLibrary.ConstrainCameraByDistance // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x208cff0
};

