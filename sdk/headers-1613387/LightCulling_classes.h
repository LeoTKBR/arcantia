// Class LightCulling.ForceCapsuleShadowsComponent
// Size: 0xf8 (Inherited: 0xd0)
struct UForceCapsuleShadowsComponent : UActorComponent {
	struct FForceCapsuleShadowsSettings Settings; // 0xd0(0x20)
	char bDisable : 1; // 0xf0(0x01)
	char pad_F0_1 : 7; // 0xf0(0x01)
	char pad_F1[0x7]; // 0xf1(0x07)

	void UpdateSettings(struct FForceCapsuleShadowsSettings NewSettings); // Function LightCulling.ForceCapsuleShadowsComponent.UpdateSettings // (Final|Native|Public|BlueprintCallable) // @ game+0x1c48f80
	void Enabled(bool& bEnabled); // Function LightCulling.ForceCapsuleShadowsComponent.Enabled // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c472b0
	void Enable(bool bEnable); // Function LightCulling.ForceCapsuleShadowsComponent.Enable // (Final|Native|Public|BlueprintCallable) // @ game+0x1c47210
	void DetachAndDestroyForceCapsuleShadows(struct AActor* Owner, struct UForceCapsuleShadowsComponent* ExistingForceCapsuleShadowsComponent); // Function LightCulling.ForceCapsuleShadowsComponent.DetachAndDestroyForceCapsuleShadows // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47050
	void DestroyForceCapsuleShadows(); // Function LightCulling.ForceCapsuleShadowsComponent.DestroyForceCapsuleShadows // (Final|Native|Public|BlueprintCallable) // @ game+0x1c47030
	void CreateAndAttachForceCapsuleShadows(struct AActor* Owner, struct FForceCapsuleShadowsSettings NewSettings, struct UForceCapsuleShadowsComponent*& NewForceCapsuleShadowsComponent, bool bTransient); // Function LightCulling.ForceCapsuleShadowsComponent.CreateAndAttachForceCapsuleShadows // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1c46ea0
};

// Class LightCulling.LightCullingLevelSettings
// Size: 0x78 (Inherited: 0x30)
struct ULightCullingLevelSettings : UDataAsset {
	struct ULightCullingSettings* LevelDefaultSettings; // 0x30(0x08)
	struct TArray<struct FLightCullingPerLevelSettings> LevelSettings; // 0x38(0x10)
	struct TArray<struct FLightCullingLevelName> DisableLevels; // 0x48(0x10)
	struct TArray<struct FName> DisableProceduralLevels; // 0x58(0x10)
	struct FSimpleBlobShadowDecalComponentMapper SimpleBlobShadowDecalComponentMapper; // 0x68(0x10)
};

// Class LightCulling.LightCullingPerLightInterface
// Size: 0x28 (Inherited: 0x28)
struct ULightCullingPerLightInterface : UInterface {
};

// Class LightCulling.LightCullingSettings
// Size: 0xd0 (Inherited: 0x30)
struct ULightCullingSettings : UDataAsset {
	enum class ELightCullingDistanceOverride DistanceOverride; // 0x30(0x01)
	char pad_31[0x3]; // 0x31(0x03)
	float MaxDrawDistanceMeters; // 0x34(0x04)
	float MaxDistanceFadeRangeMeters; // 0x38(0x04)
	float AutoMaxDistanceFadeRangePercentage; // 0x3c(0x04)
	float SuspiciouslyLargeMaxDrawDistanceMeters; // 0x40(0x04)
	float MovableShadowsStartDistanceMeters; // 0x44(0x04)
	int32_t LimitMovableShadowCastingLights; // 0x48(0x04)
	float NonMovableShadowsStartDistanceMeters; // 0x4c(0x04)
	int32_t LimitNonMovableShadowCastingLights; // 0x50(0x04)
	float AffectVolumetricLightingStartDistanceMeters; // 0x54(0x04)
	int32_t LimitAffectVolumetricLightingLights; // 0x58(0x04)
	float VolumetricScatteringDistanceMeters; // 0x5c(0x04)
	float VolumetricScatteringFadeRangeMeters; // 0x60(0x04)
	int32_t LimitVolumetricScatteringLights; // 0x64(0x04)
	float VolumetricShadowStartDistanceMeters; // 0x68(0x04)
	int32_t LimitVolumetricShadowingLights; // 0x6c(0x04)
	float AffectTranslucentLightingStartDistanceMeters; // 0x70(0x04)
	int32_t LimitAffectTranslucentLightingLights; // 0x74(0x04)
	float ContactShadowsStartDistanceMeters; // 0x78(0x04)
	int32_t LimitContactShadowingLights; // 0x7c(0x04)
	float MoveableLightStartDistanceMeters; // 0x80(0x04)
	int32_t LimitMoveableLights; // 0x84(0x04)
	float TickingLightStartDistanceMeters; // 0x88(0x04)
	float CharacterProjectedShadowsEndMeters; // 0x8c(0x04)
	int32_t MaxCharacterProjectedShadows; // 0x90(0x04)
	float CapsuleShadowsEndMeters; // 0x94(0x04)
	int32_t MaxCharacterCapsuleShadows; // 0x98(0x04)
	float CharacterContactShadowsStartMeters; // 0x9c(0x04)
	float CharacterContactShadowsEndMeters; // 0xa0(0x04)
	int32_t MaxCharacterContactShadows; // 0xa4(0x04)
	float BlobShadowsEndMeters; // 0xa8(0x04)
	int32_t MaxCharacterBlobShadows; // 0xac(0x04)
	float CharacterIndirectCapsuleShadowsEndMeters; // 0xb0(0x04)
	float CapsuleIndirectShadowMinVisibility; // 0xb4(0x04)
	int32_t MaxCharacterIndirectCapsuleShadows; // 0xb8(0x04)
	float CharacterLightChannelEndMeters; // 0xbc(0x04)
	int32_t MaxCharactersInLightChannel; // 0xc0(0x04)
	struct FLightCullingCameraSetup CameraSetup; // 0xc4(0x04)
	float DistanceCulledUpdateMarginMeters; // 0xc8(0x04)
	char bControlMovableShadowsStart : 1; // 0xcc(0x01)
	char bControlNonMovableShadowsStart : 1; // 0xcc(0x01)
	char bControlVolumetricIntensity : 1; // 0xcc(0x01)
	char bControlVolumetricShadow : 1; // 0xcc(0x01)
	char bControlAffectVolumetricLighting : 1; // 0xcc(0x01)
	char bControlAffectTranslucentLighting : 1; // 0xcc(0x01)
	char bControlContactShadows : 1; // 0xcc(0x01)
	char bControlMoveable : 1; // 0xcc(0x01)
	char bControlTicking : 1; // 0xcd(0x01)
	char bAutoMaxDistanceFadeRangePercentage : 1; // 0xcd(0x01)
	char bLimitMovableShadowCastingLights : 1; // 0xcd(0x01)
	char bLimitNonMovableShadowCastingLights : 1; // 0xcd(0x01)
	char bLimitVolumetricScatteringLights : 1; // 0xcd(0x01)
	char bLimitVolumetricShadowingLights : 1; // 0xcd(0x01)
	char bLimitAffectVolumetricLighting : 1; // 0xcd(0x01)
	char bLimitAffectTranslucentLighting : 1; // 0xcd(0x01)
	char bLimitContactShadowingLights : 1; // 0xce(0x01)
	char bLimitMoveableLights : 1; // 0xce(0x01)
	char bLimitCharacterProjectedShadows : 1; // 0xce(0x01)
	char bLimitCharacterCapsuleShadows : 1; // 0xce(0x01)
	char bLimitCharactersInLightChannel : 1; // 0xce(0x01)
	char bEnableCharacterIndirectCapsuleShadows : 1; // 0xce(0x01)
	char bLimitCharacterIndirectCapsuleShadows : 1; // 0xce(0x01)
	char bLimitCharacterContactShadows : 1; // 0xce(0x01)
	char bUseCharacterContactShadowsStart : 1; // 0xcf(0x01)
	char bUseCharacterContactShadowsEnd : 1; // 0xcf(0x01)
	char bDisablePlayerContactShadows : 1; // 0xcf(0x01)
	char bEnableCharacterBlobShadows : 1; // 0xcf(0x01)
	char bLimitCharacterBlobShadows : 1; // 0xcf(0x01)
	char bEnableCharacterFadeOut : 1; // 0xcf(0x01)
	char bUseTrueLightShapes : 1; // 0xcf(0x01)
	char pad_CF_7 : 1; // 0xcf(0x01)
};

// Class LightCulling.LightCullingSingleton
// Size: 0x3e8 (Inherited: 0x248)
struct ALightCullingSingleton : AActor {
	struct ULightCullingSettings* BaseSettings; // 0x248(0x08)
	struct TArray<struct TWeakObjectPtr<struct UObject>> ExternalDisable; // 0x250(0x10)
	bool bExternalConsoleDisable; // 0x260(0x01)
	char pad_261[0x3]; // 0x261(0x03)
	struct FCharacterLightingFeaturesSettingsOverride CharacterLightingFeaturesOverride; // 0x264(0x4c)
	struct ULightCullingSettings* OverrideSettings; // 0x2b0(0x08)
	bool bEnabled; // 0x2b8(0x01)
	char pad_2B9[0x7]; // 0x2b9(0x07)
	struct FLightCulling LightCulling; // 0x2c0(0x60)
	struct FCharacterLightingFeatures CharacterLightingFeatures; // 0x320(0xb8)
	struct ULightMobilityManager* MobilityManager; // 0x3d8(0x08)
	bool bFirstUpdate; // 0x3e0(0x01)
	char pad_3E1[0x7]; // 0x3e1(0x07)

	void SetVolumetricScatteringIntensity(struct ULightComponent* light, float VolumetricScatteringIntensity); // Function LightCulling.LightCullingSingleton.SetVolumetricScatteringIntensity // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48ec0
	void SetOverrideCharacterLightingFeaturesLerp(struct UObject* WorldContextObject, struct UObject* OverrideOwner, float Lerp); // Function LightCulling.LightCullingSingleton.SetOverrideCharacterLightingFeaturesLerp // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48dc0
	void SetMobility(struct ULightComponent* light, enum class EComponentMobility Mobility); // Function LightCulling.LightCullingSingleton.SetMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48d00
	void SetMaxDrawDistance(struct ULightComponent* light, float MaxDrawDistance); // Function LightCulling.LightCullingSingleton.SetMaxDrawDistance // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48c40
	void SetMaxDistanceFadeRange(struct ULightComponent* light, float MaxDistanceFadeRange); // Function LightCulling.LightCullingSingleton.SetMaxDistanceFadeRange // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48b80
	void SetLightShadowSlopeBias(struct ULocalLightComponent* light, float ShadowSlopeBias); // Function LightCulling.LightCullingSingleton.SetLightShadowSlopeBias // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48ac0
	void SetLightShadowSharpen(struct ULocalLightComponent* light, float ShadowSharpen); // Function LightCulling.LightCullingSingleton.SetLightShadowSharpen // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48a00
	void SetLightShadowResolutionScale(struct ULocalLightComponent* light, float ShadowResolutionScale); // Function LightCulling.LightCullingSingleton.SetLightShadowResolutionScale // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48940
	void SetLightShadowBias(struct ULocalLightComponent* light, float ShadowBias); // Function LightCulling.LightCullingSingleton.SetLightShadowBias // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48880
	void SetContactShadowLength(struct ULightComponent* light, float ContactShadowLength); // Function LightCulling.LightCullingSingleton.SetContactShadowLength // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c487c0
	void SetCastVolumetricShadow(struct ULightComponent* light, bool bCastVolumetricShadow); // Function LightCulling.LightCullingSingleton.SetCastVolumetricShadow // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48700
	void SetCastShadowsThreshold(struct ULightComponent* light, enum class EShadowQualityLevels ShadowQualityLevel); // Function LightCulling.LightCullingSingleton.SetCastShadowsThreshold // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48640
	void SetCastDynamicShadows(struct ULightComponent* light, bool bCastShadows); // Function LightCulling.LightCullingSingleton.SetCastDynamicShadows // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48580
	void PushSettings(struct UObject* WorldContextObject, struct ULightCullingSettings* Settings); // Function LightCulling.LightCullingSingleton.PushSettings // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c484c0
	void PopSettings(struct UObject* WorldContextObject, struct ULightCullingSettings* Settings); // Function LightCulling.LightCullingSingleton.PopSettings // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48400
	void OverrideCharacterLightingFeatures(struct UObject* WorldContextObject, struct UObject* OverrideOwner, struct FCharacterLightingFeaturesSettings TargetSettings, float Lerp); // Function LightCulling.LightCullingSingleton.OverrideCharacterLightingFeatures // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c48290
	bool LightCullingUnmanageLightsMobility(struct AActor* Actor, bool bRestoreMobility); // Function LightCulling.LightCullingSingleton.LightCullingUnmanageLightsMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c480a0
	bool LightCullingUnmanageLightMobility(struct ULocalLightComponent* light, bool bRestoreMobility); // Function LightCulling.LightCullingSingleton.LightCullingUnmanageLightMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47fd0
	void LightCullingRemoveIgnoreCharacter(struct ACharacter* Character, bool& bRemoved); // Function LightCulling.LightCullingSingleton.LightCullingRemoveIgnoreCharacter // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1c47ee0
	bool LightCullingManageLightsMobility(struct AActor* Actor); // Function LightCulling.LightCullingSingleton.LightCullingManageLightsMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47e50
	bool LightCullingManageLightMobility(struct ULocalLightComponent* light); // Function LightCulling.LightCullingSingleton.LightCullingManageLightMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47dc0
	bool LightCullingIsManagingLightMobility(struct ULocalLightComponent* light); // Function LightCulling.LightCullingSingleton.LightCullingIsManagingLightMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47d30
	void LightCullingIsIgnoredLight(struct ULightComponent* light, bool& bIsIgnoredLight); // Function LightCulling.LightCullingSingleton.LightCullingIsIgnoredLight // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c47c20
	void LightCullingIsIgnoreCharacter(struct ACharacter* Character, bool& bIsIgnoredCharacter); // Function LightCulling.LightCullingSingleton.LightCullingIsIgnoreCharacter // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c47b30
	void LightCullingIgnoreLights(struct TArray<struct ULightComponent*> Lights, bool bIgnoreLight); // Function LightCulling.LightCullingSingleton.LightCullingIgnoreLights // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c479c0
	void LightCullingIgnoreLight(struct ULightComponent* light, bool bIgnoreLight); // Function LightCulling.LightCullingSingleton.LightCullingIgnoreLight // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c478d0
	void LightCullingAddIgnoreCharacter(struct ACharacter* Character, bool& bAdded); // Function LightCulling.LightCullingSingleton.LightCullingAddIgnoreCharacter // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1c477e0
	void GetLightStatus(struct ULightComponent* light, enum class ELightCullingLightStatus& status); // Function LightCulling.LightCullingSingleton.GetLightStatus // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c47710
	void GetEnabled(struct UObject* WorldContextObject, bool& Enabled); // Function LightCulling.LightCullingSingleton.GetEnabled // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1c47640
	void GetCurrentSettings(struct UObject* WorldContextObject, struct ULightCullingSettings*& Settings); // Function LightCulling.LightCullingSingleton.GetCurrentSettings // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1c47570
	void GetCastShadowsThreshold(struct ULightComponent* light, enum class EShadowQualityLevels& ShadowQualityLevel); // Function LightCulling.LightCullingSingleton.GetCastShadowsThreshold // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c474a0
	void GetBaseCharacterLightingFeatures(struct UObject* WorldContextObject, struct FCharacterLightingFeaturesSettings& CharacterLightingFeaturesSettings); // Function LightCulling.LightCullingSingleton.GetBaseCharacterLightingFeatures // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1c473d0
	void Flush(struct ULightComponent* light); // Function LightCulling.LightCullingSingleton.Flush // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47350
	void DisableStart(struct UObject* WorldContextObject); // Function LightCulling.LightCullingSingleton.DisableStart // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47190
	void DisableEnd(struct UObject* WorldContextObject); // Function LightCulling.LightCullingSingleton.DisableEnd // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c47110
	void ClearOverrideCharacterLightingFeatures(struct UObject* WorldContextObject, struct UObject* OverrideOwner); // Function LightCulling.LightCullingSingleton.ClearOverrideCharacterLightingFeatures // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1c46de0
};

// Class LightCulling.LightMobilityManager
// Size: 0x88 (Inherited: 0x28)
struct ULightMobilityManager : UObject {
	char pad_28[0x50]; // 0x28(0x50)
	struct UWorld* World; // 0x78(0x08)
	bool bAutoManageMobility; // 0x80(0x01)
	char pad_81[0x7]; // 0x81(0x07)
};

// Class LightCulling.LightStatsSingleton
// Size: 0x248 (Inherited: 0x248)
struct ALightStatsSingleton : AActor {
};

// Class LightCulling.LightTickInterface
// Size: 0x28 (Inherited: 0x28)
struct ULightTickInterface : UInterface {

	void OnExitLightTickRange(struct ULightComponent* LightComponent); // Function LightCulling.LightTickInterface.OnExitLightTickRange // (Native|Event|Public|BlueprintEvent) // @ game+0x1c48200
	void OnEnterLightTickRange(struct ULightComponent* LightComponent); // Function LightCulling.LightTickInterface.OnEnterLightTickRange // (Native|Event|Public|BlueprintEvent) // @ game+0x1c48170
};

// Class LightCulling.PointLightComponentWithCullingSettings
// Size: 0x3f0 (Inherited: 0x3e0)
struct UPointLightComponentWithCullingSettings : UPointLightComponent {
	struct FLightCullingPerLightSettings LightCullingSettings; // 0x3e0(0x03)
	char pad_3E3[0xd]; // 0x3e3(0x0d)
};

// Class LightCulling.PointLightWithCullingSettings
// Size: 0x260 (Inherited: 0x258)
struct APointLightWithCullingSettings : Alight {
	struct UPointLightComponentWithCullingSettings* PointLightComponent; // 0x258(0x08)

	void Copy(); // Function LightCulling.PointLightWithCullingSettings.Copy // (Final|Native|Public) // @ game+0x10f9230
};

// Class LightCulling.RectLightComponentWithCullingSettings
// Size: 0x3f0 (Inherited: 0x3e0)
struct URectLightComponentWithCullingSettings : URectLightComponent {
	char pad_3E0[0x8]; // 0x3e0(0x08)
	struct FLightCullingPerLightSettings LightCullingSettings; // 0x3e8(0x03)
	char pad_3EB[0x5]; // 0x3eb(0x05)
};

// Class LightCulling.RectLightWithCullingSettings
// Size: 0x260 (Inherited: 0x258)
struct ARectLightWithCullingSettings : Alight {
	struct URectLightComponentWithCullingSettings* RectLightComponent; // 0x258(0x08)

	void Copy(); // Function LightCulling.RectLightWithCullingSettings.Copy // (Final|Native|Public) // @ game+0x10f9230
};

// Class LightCulling.SimpleBlobShadowDecalCharacterComponent
// Size: 0x5b0 (Inherited: 0x5b0)
struct USimpleBlobShadowDecalCharacterComponent : USimpleBlobShadowDecalComponent {
};

// Class LightCulling.SimpleBlobShadowDecalComponent
// Size: 0x5b0 (Inherited: 0x570)
struct USimpleBlobShadowDecalComponent : UDecalComponent {
	float Scale; // 0x568(0x04)
	float ZTweak; // 0x56c(0x04)
	float MaxDrawDistance; // 0x570(0x04)
	float InAirFadeDistanceStart; // 0x574(0x04)
	float InAirFadeDistance; // 0x578(0x04)
	float MinOpacityDistance; // 0x57c(0x04)
	float MinOpacity; // 0x580(0x04)
	float MaxOpacityDistance; // 0x584(0x04)
	float MaxOpacity; // 0x588(0x04)
	bool bUseBoundsCenter; // 0x58c(0x01)
	char pad_58D[0x3]; // 0x58d(0x03)
	struct UMaterialInterface* DefaultDecalMaterial; // 0x590(0x08)
	struct UMaterialInstanceDynamic* DecalMID; // 0x598(0x08)
	bool bEnabled; // 0x5a0(0x01)
	char pad_5A1[0xf]; // 0x5a1(0x0f)
};

// Class LightCulling.SimpleBlobShadowDecalNoDrawComponent
// Size: 0x5b0 (Inherited: 0x5b0)
struct USimpleBlobShadowDecalNoDrawComponent : USimpleBlobShadowDecalComponent {
};

// Class LightCulling.SpotLightComponentWithCullingSettings
// Size: 0x3f0 (Inherited: 0x3e0)
struct USpotLightComponentWithCullingSettings : USpotLightComponent {
	char pad_3E0[0x8]; // 0x3e0(0x08)
	struct FLightCullingPerLightSettings LightCullingSettings; // 0x3e8(0x03)
	char pad_3EB[0x5]; // 0x3eb(0x05)
};

// Class LightCulling.SpotLightWithCullingSettings
// Size: 0x260 (Inherited: 0x258)
struct ASpotLightWithCullingSettings : Alight {
	struct USpotLightComponentWithCullingSettings* SpotLightComponent; // 0x258(0x08)

	void Copy(); // Function LightCulling.SpotLightWithCullingSettings.Copy // (Final|Native|Public) // @ game+0x10f9230
};

