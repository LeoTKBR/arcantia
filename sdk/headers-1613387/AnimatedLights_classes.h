// Class AnimatedLights.AnimatedLightClusterComponent
// Size: 0x260 (Inherited: 0x220)
struct UAnimatedLightClusterComponent : USceneComponent {
	struct UAnimatedLightsClusterSettings* CullingSettings; // 0x218(0x08)
	struct TArray<struct TWeakObjectPtr<struct ULightComponent>> LightComponents; // 0x220(0x10)
	char pad_230[0x10]; // 0x230(0x10)
	float MaxVisibleDistance; // 0x240(0x04)
	float SleepDeltaTime; // 0x244(0x04)
	char pad_248[0x10]; // 0x248(0x10)
	bool bCanForceUpdates; // 0x258(0x01)
	char pad_259[0x7]; // 0x259(0x07)

	void RebuildLights(); // Function AnimatedLights.AnimatedLightClusterComponent.RebuildLights // (Final|Native|Public) // @ game+0x1c81140
};

// Class AnimatedLights.AnimatedLightClusterComponentAuto
// Size: 0x260 (Inherited: 0x260)
struct UAnimatedLightClusterComponentAuto : UAnimatedLightClusterComponent {
};

// Class AnimatedLights.AnimatedLightClusterComponentChildOfLight
// Size: 0x260 (Inherited: 0x260)
struct UAnimatedLightClusterComponentChildOfLight : UAnimatedLightClusterComponent {
};

// Class AnimatedLights.AnimatedLightComponent
// Size: 0x2c0 (Inherited: 0x270)
struct UAnimatedLightComponent : UAnimatedLightComponentBase {
	struct UCurveLinearColor* ColorCurve_DEPRICATED; // 0x270(0x08)
	struct UCurveFloat* IntensityCurve_DEPRICATED; // 0x278(0x08)
	float WaveSpeed1; // 0x280(0x04)
	float WaveSpeed2; // 0x284(0x04)
	float MinIntensity; // 0x288(0x04)
	enum class EAnimatedLightComponentNoiseType IntensityNoiseType; // 0x28c(0x01)
	char pad_28D[0x3]; // 0x28d(0x03)
	float IntensityNoiseSpeed; // 0x290(0x04)
	float IntensityNoiseFactor; // 0x294(0x04)
	enum class EAnimatedLightComponentNoiseType HueNoiseType; // 0x298(0x01)
	char pad_299[0x3]; // 0x299(0x03)
	float HueNoiseSpeed; // 0x29c(0x04)
	float HueNoiseAmount; // 0x2a0(0x04)
	enum class EAnimatedLightComponentNoiseType SaturationNoiseType; // 0x2a4(0x01)
	char pad_2A5[0x3]; // 0x2a5(0x03)
	float SaturationNoiseSpeed; // 0x2a8(0x04)
	float SaturationNoiseAmount; // 0x2ac(0x04)
	char UseMathBased : 1; // 0x2b0(0x01)
	char bAddIntensityNoise : 1; // 0x2b0(0x01)
	char bAddHSVNoise : 1; // 0x2b0(0x01)
	char bLoopColorCurve_DEPRICATED : 1; // 0x2b0(0x01)
	char bLoopIntensityCurve_DEPRICATED : 1; // 0x2b0(0x01)
	char pad_2B0_5 : 3; // 0x2b0(0x01)
	char pad_2B1[0xf]; // 0x2b1(0x0f)
};

// Class AnimatedLights.AnimatedLightComponentBase
// Size: 0x270 (Inherited: 0x260)
struct UAnimatedLightComponentBase : UAnimatedLightClusterComponentAuto {
	float StartOffset; // 0x260(0x04)
	float DurationScale; // 0x264(0x04)
	char bDeepScanChildren : 1; // 0x268(0x01)
	char bEnabled : 1; // 0x268(0x01)
	char RandomizeStartOffset : 1; // 0x268(0x01)
	char pad_268_3 : 5; // 0x268(0x01)
	char pad_269[0x3]; // 0x269(0x03)
	float Time; // 0x26c(0x04)

	void IsAnimatedLightEnabled(bool& bIsEnabled); // Function AnimatedLights.AnimatedLightComponentBase.IsAnimatedLightEnabled // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1c80fa0
	void EnableAnimatedLight(bool bEnable); // Function AnimatedLights.AnimatedLightComponentBase.EnableAnimatedLight // (Final|Native|Public|BlueprintCallable) // @ game+0x1c80aa0
	void DisableAnimatedLight(); // Function AnimatedLights.AnimatedLightComponentBase.DisableAnimatedLight // (Final|Native|Public|BlueprintCallable) // @ game+0x1c80a80
};

// Class AnimatedLights.AnimatedLightComponentLean
// Size: 0x280 (Inherited: 0x270)
struct UAnimatedLightComponentLean : UAnimatedLightComponentBase {
	struct UAnimatedLightSettingsAsset* Settings; // 0x270(0x08)
	char pad_278[0x8]; // 0x278(0x08)
};

// Class AnimatedLights.AnimatedLightParametersComponent
// Size: 0x250 (Inherited: 0x230)
struct UAnimatedLightParametersComponent : UAnimatedLightParametersComponentAuto {
	struct TArray<struct FAnimatedLightExtraSetupMaterialParameter> MaterialParameters; // 0x230(0x10)
	struct TArray<struct FAnimatedLightExtraSetupNiagaraParameter> NiagaraParameters; // 0x240(0x10)

	bool RemoveAnimatedLightParameters(); // Function AnimatedLights.AnimatedLightParametersComponent.RemoveAnimatedLightParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1c81480
	bool RemoveAnimatedLightParameter(struct FName Parameter); // Function AnimatedLights.AnimatedLightParametersComponent.RemoveAnimatedLightParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1c813e0
	bool RemoveAnimatedLightNiagaraParameters(struct UNiagaraComponent* NiagaraComponent); // Function AnimatedLights.AnimatedLightParametersComponent.RemoveAnimatedLightNiagaraParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1c81340
	bool RemoveAnimatedLightNiagaraParameter(struct FName Parameter); // Function AnimatedLights.AnimatedLightParametersComponent.RemoveAnimatedLightNiagaraParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1c812a0
	bool RemoveAnimatedLightMaterialParameters(struct UMaterialInstanceDynamic* MaterialInstanceDynamic); // Function AnimatedLights.AnimatedLightParametersComponent.RemoveAnimatedLightMaterialParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1c81200
	bool RemoveAnimatedLightMaterialParameter(struct FName Parameter); // Function AnimatedLights.AnimatedLightParametersComponent.RemoveAnimatedLightMaterialParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1c81160
	bool AddAnimatedLightNiagaraParameters(struct UNiagaraComponent* NiagaraComponent, struct TArray<struct FAnimatedLightExtraParameter> ParameterList); // Function AnimatedLights.AnimatedLightParametersComponent.AddAnimatedLightNiagaraParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1c80800
	bool AddAnimatedLightNiagaraParameter(struct UNiagaraComponent* NiagaraComponent, struct FAnimatedLightExtraParameter Parameter); // Function AnimatedLights.AnimatedLightParametersComponent.AddAnimatedLightNiagaraParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1c806e0
	bool AddAnimatedLightMaterialParameters(struct UMaterialInstanceDynamic* MaterialInstanceDynamic, struct TArray<struct FAnimatedLightExtraParameter> ParameterList); // Function AnimatedLights.AnimatedLightParametersComponent.AddAnimatedLightMaterialParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1c805b0
	bool AddAnimatedLightMaterialParameter(struct UMaterialInstanceDynamic* MaterialInstanceDynamic, struct FAnimatedLightExtraParameter Parameter); // Function AnimatedLights.AnimatedLightParametersComponent.AddAnimatedLightMaterialParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1c80490
};

// Class AnimatedLights.AnimatedLightParametersComponentAuto
// Size: 0x230 (Inherited: 0x220)
struct UAnimatedLightParametersComponentAuto : UAnimatedLightParametersComponentBase {
	struct ULightComponent* ForceLightComponent; // 0x220(0x08)
	bool bUseForceLightComponent; // 0x228(0x01)
	char pad_229[0x7]; // 0x229(0x07)
};

// Class AnimatedLights.AnimatedLightParametersComponentBase
// Size: 0x220 (Inherited: 0x220)
struct UAnimatedLightParametersComponentBase : USceneComponent {
	bool bEnabled; // 0x218(0x01)

	void SetEnabled(bool bNewEnabled); // Function AnimatedLights.AnimatedLightParametersComponentBase.SetEnabled // (Final|Native|Public|BlueprintCallable) // @ game+0x1c81820
};

// Class AnimatedLights.AnimatedLightPluginSettings
// Size: 0x40 (Inherited: 0x30)
struct UAnimatedLightPluginSettings : UDataAsset {
	struct TArray<struct FName> InOrderBuckets; // 0x30(0x10)
};

// Class AnimatedLights.AnimatedLightSettingsAsset
// Size: 0x68 (Inherited: 0x30)
struct UAnimatedLightSettingsAsset : UDataAsset {
	struct FAnimatedLightSettings Settings; // 0x30(0x34)
	char pad_64[0x4]; // 0x64(0x04)
};

// Class AnimatedLights.AnimatedLightWorldData
// Size: 0x120 (Inherited: 0x28)
struct UAnimatedLightWorldData : UObject {
	struct UAnimatedLightPluginSettings* Settings; // 0x28(0x08)
	char pad_30[0xf0]; // 0x30(0xf0)
};

// Class AnimatedLights.AnimatedLightsAPI
// Size: 0x28 (Inherited: 0x28)
struct UAnimatedLightsAPI : UBlueprintFunctionLibrary {

	bool UnpauseAnimatedLights(struct UObject* WorldContextObject, struct UObject* PauseOwner); // Function AnimatedLights.AnimatedLightsAPI.UnpauseAnimatedLights // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c81a80
	bool UnpauseAnimatedLight(struct UObject* WorldContextObject, struct ULightComponent* LightComponent, struct UObject* PauseOwner); // Function AnimatedLights.AnimatedLightsAPI.UnpauseAnimatedLight // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c81980
	bool SetAnimatedLightIntensity(struct ULightComponent* light, float Intensity, bool bSetEvenIfNotAnimated); // Function AnimatedLights.AnimatedLightsAPI.SetAnimatedLightIntensity // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c81720
	bool SetAnimatedLightColorIntensity(struct ULightComponent* light, struct FLinearColor Color, float Intensity, bool bSetEvenIfNotAnimated); // Function AnimatedLights.AnimatedLightsAPI.SetAnimatedLightColorIntensity // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x1c815d0
	bool SetAnimatedLightColor(struct ULightComponent* light, struct FLinearColor Color, bool bSetEvenIfNotAnimated); // Function AnimatedLights.AnimatedLightsAPI.SetAnimatedLightColor // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x1c814b0
	bool PauseAnimatedLight(struct UObject* WorldContextObject, struct ULightComponent* LightComponent, struct UObject* PauseOwner); // Function AnimatedLights.AnimatedLightsAPI.PauseAnimatedLight // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c81040
	void IsAnimatedLight(struct ULightComponent* light, bool& bIsAnimatedLight); // Function AnimatedLights.AnimatedLightsAPI.IsAnimatedLight // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c80ed0
	bool GetAnimatedLightIntensity(struct ULightComponent* light, float& Intensity, bool bGetEvenIfNotAnimated); // Function AnimatedLights.AnimatedLightsAPI.GetAnimatedLightIntensity // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1c80db0
	bool GetAnimatedLightColorIntensity(struct ULightComponent* light, struct FLinearColor& Color, float& Intensity, bool bGetEvenIfNotAnimated); // Function AnimatedLights.AnimatedLightsAPI.GetAnimatedLightColorIntensity // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x1c80c50
	bool GetAnimatedLightColor(struct ULightComponent* light, struct FLinearColor& Color, bool bGetEvenIfNotAnimated); // Function AnimatedLights.AnimatedLightsAPI.GetAnimatedLightColor // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x1c80b30
	bool AnimatedLightIsPaused(struct UObject* WorldContextObject, struct ULightComponent* LightComponent, struct UObject* PauseOwner, bool& bPaused); // Function AnimatedLights.AnimatedLightsAPI.AnimatedLightIsPaused // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c80930
};

// Class AnimatedLights.AnimatedLightsClusterSettings
// Size: 0x58 (Inherited: 0x30)
struct UAnimatedLightsClusterSettings : UDataAsset {
	float TickEveryFrameDistanceMeters; // 0x30(0x04)
	float SlowTickDistanceMeters; // 0x34(0x04)
	float SlowTickRateSeconds; // 0x38(0x04)
	float MaxTickEveryFrameDistanceMeters; // 0x3c(0x04)
	float MaxSlowTickDistanceMeters; // 0x40(0x04)
	float InverseRange; // 0x44(0x04)
	float MaxInverseRange; // 0x48(0x04)
	float SlowTickInverseRange; // 0x4c(0x04)
	bool bAutoScale; // 0x50(0x01)
	char pad_51[0x7]; // 0x51(0x07)

	void SetRange(float NewTickEveryFrameDistanceMeters, float NewSlowTickDistanceMeters); // Function AnimatedLights.AnimatedLightsClusterSettings.SetRange // (Final|Native|Public|BlueprintCallable) // @ game+0x1c818b0
};

// Class AnimatedLights.AnimatedLightsSingleton
// Size: 0x250 (Inherited: 0x248)
struct AAnimatedLightsSingleton : AActor {
	struct UAnimatedLightWorldData* WorldData; // 0x248(0x08)
};

