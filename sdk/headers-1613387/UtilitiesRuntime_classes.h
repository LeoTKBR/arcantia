// Class UtilitiesRuntime.BlueprintHelper
// Size: 0x28 (Inherited: 0x28)
struct UBlueprintHelper : UBlueprintFunctionLibrary {

	struct TArray<struct FString> SortStrings(struct TArray<struct FString> Strings); // Function UtilitiesRuntime.BlueprintHelper.SortStrings // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7cff0
	struct TArray<struct FName> SortNames(struct TArray<struct FName> Names); // Function UtilitiesRuntime.BlueprintHelper.SortNames // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x112a310
	struct TArray<int32_t> SortInts(struct TArray<int32_t> Ints); // Function UtilitiesRuntime.BlueprintHelper.SortInts // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7cec0
	bool SkipCriticalLoad(); // Function UtilitiesRuntime.BlueprintHelper.SkipCriticalLoad // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7ce90
	bool SetSceneComponentMobility(struct USceneComponent* SceneComp, enum class EComponentMobility NewMobility); // Function UtilitiesRuntime.BlueprintHelper.SetSceneComponentMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7ca80
	struct UObject* ResolveSoftClassReference(struct TSoftClassPtr<UObject> Class); // Function UtilitiesRuntime.BlueprintHelper.ResolveSoftClassReference // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f7c630
	void RemoveDataTableRow(struct UDataTable* Table, struct FName RowName); // Function UtilitiesRuntime.BlueprintHelper.RemoveDataTableRow // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c570
	struct TArray<struct FLandscapeRoadData> RecursiveGetLandscapeRoadsDataFromProxy(struct ALandscapeProxy* Prxy); // Function UtilitiesRuntime.BlueprintHelper.RecursiveGetLandscapeRoadsDataFromProxy // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c4d0
	struct TArray<struct FLandscapeRoadData> RecursiveGetLandscapeRoadsData(); // Function UtilitiesRuntime.BlueprintHelper.RecursiveGetLandscapeRoadsData // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c480
	bool PositionCameraToFitActor(struct UCameraComponent* Camera, struct AActor* Actor, struct TArray<struct FString> OnlyTheseComponents, float Padding, float AspectRatio); // Function UtilitiesRuntime.BlueprintHelper.PositionCameraToFitActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c170
	void LoadSyncronousStaticMesh(struct TSoftObjectPtr<UStaticMesh> UnloadedMesh, struct UStaticMesh*& LoadedMesh); // Function UtilitiesRuntime.BlueprintHelper.LoadSyncronousStaticMesh // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7bf20
	void LoadSyncronousActorClass(struct TSoftClassPtr<AActor> UnloadedClass, struct UObject*& LoadedClass); // Function UtilitiesRuntime.BlueprintHelper.LoadSyncronousActorClass // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7bdd0
	bool IsPointOnCamera(struct UObject* WorldContextObject, struct FVector Point, float MarginPercent, int32_t PlayerIndex); // Function UtilitiesRuntime.BlueprintHelper.IsPointOnCamera // (Final|Native|Static|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x5f7bc80
	void IsPlayerCharacter(struct AActor* Actor, enum class EIsPlayer& Branches); // Function UtilitiesRuntime.BlueprintHelper.IsPlayerCharacter // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7bbb0
	bool IsObjectInGameWorld(struct UObject* Object); // Function UtilitiesRuntime.BlueprintHelper.IsObjectInGameWorld // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7bb20
	struct TArray<struct FString> GetWorldOptions(struct UObject* WorldContextObject); // Function UtilitiesRuntime.BlueprintHelper.GetWorldOptions // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f7b800
	struct UWorld* GetWorldFromLevelScriptable(struct ULevel* InLevel); // Function UtilitiesRuntime.BlueprintHelper.GetWorldFromLevelScriptable // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f7b770
	struct UWorld* GetWorldFromLevel(struct ULevel* InLevel); // Function UtilitiesRuntime.BlueprintHelper.GetWorldFromLevel // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f7b770
	struct ULevel* GetPersistentLevel(struct UObject* WorldContextObject); // Function UtilitiesRuntime.BlueprintHelper.GetPersistentLevel // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f79a30
	struct ULevel* GetLoadedLevelFromStreamingLevel(struct ULevelStreaming* InStreamingLevel); // Function UtilitiesRuntime.BlueprintHelper.GetLoadedLevelFromStreamingLevel // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f799a0
	struct FString GetLevelName(struct ULevel* InLevel); // Function UtilitiesRuntime.BlueprintHelper.GetLevelName // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f79850
	struct ULevel* GetLevelFromActorScriptable(struct AActor* InActor); // Function UtilitiesRuntime.BlueprintHelper.GetLevelFromActorScriptable // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f797c0
	struct ULevel* GetLevelFromActor(struct AActor* InActor); // Function UtilitiesRuntime.BlueprintHelper.GetLevelFromActor // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f797c0
	struct ULevel* GetCurrentLevel(struct UObject* WorldContextObject); // Function UtilitiesRuntime.BlueprintHelper.GetCurrentLevel // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f79540
	bool GetCameraPositionToFitActor(struct AActor* Actor, struct FVector CameraDir, float HorizontalFieldOfView, float AspectRatio, struct FVector& OutCameraPos, struct FVector& OutTargetPos, struct TArray<struct FString> OnlyTheseComponents, float Padding); // Function UtilitiesRuntime.BlueprintHelper.GetCameraPositionToFitActor // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f791d0
	void GetActorBounds(struct AActor* Actor, struct FVector& Origin, struct FVector& BoxExtent); // Function UtilitiesRuntime.BlueprintHelper.GetActorBounds // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x5f78e70
	struct FBox GetActorBoundingBox(struct AActor* Actor); // Function UtilitiesRuntime.BlueprintHelper.GetActorBoundingBox // (Final|Native|Static|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x5f78dd0
	struct FBox GetAccurateActorBounds(struct AActor* Actor, struct TArray<struct FString> OnlyTheseComponents); // Function UtilitiesRuntime.BlueprintHelper.GetAccurateActorBounds // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x5f78bf0
	bool ForceUnloadLevels(); // Function UtilitiesRuntime.BlueprintHelper.ForceUnloadLevels // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78bc0
	bool ForceSimpleLevels(); // Function UtilitiesRuntime.BlueprintHelper.ForceSimpleLevels // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78b90
	bool ForceLoadMaps(); // Function UtilitiesRuntime.BlueprintHelper.ForceLoadMaps // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78b60
	bool ForceFullLevels(); // Function UtilitiesRuntime.BlueprintHelper.ForceFullLevels // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78b30
	bool FloatCurve_FindTimeFromValue(struct UCurveFloat* CurveFloat, float InValue, float& OutValue); // Function UtilitiesRuntime.BlueprintHelper.FloatCurve_FindTimeFromValue // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f78a20
	struct ULevelStreaming* FindLevelStreamingForLevel(struct ULevel* InLevel); // Function UtilitiesRuntime.BlueprintHelper.FindLevelStreamingForLevel // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f788c0
	float EvaluateFloatCurve(struct FInterpCurveFloat& InterpFloatCurve, float Pos, float DefaultValue); // Function UtilitiesRuntime.BlueprintHelper.EvaluateFloatCurve // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f78780
	bool DisplayMapName(); // Function UtilitiesRuntime.BlueprintHelper.DisplayMapName // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78510
	struct FInterpCurveFloat CreateFloatCurve(struct TArray<float> Values); // Function UtilitiesRuntime.BlueprintHelper.CreateFloatCurve // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78160
	void CompareAgainstHashKey(struct FString S, int32_t Key, enum class ETwoBranches& Branches); // Function UtilitiesRuntime.BlueprintHelper.CompareAgainstHashKey // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f78040
};

// Class UtilitiesRuntime.CurtainStageSettings
// Size: 0x38 (Inherited: 0x28)
struct UCurtainStageSettings : UObject {
	struct TArray<struct FCurtainStageEntry> CurtainStages; // 0x28(0x10)
};

// Class UtilitiesRuntime.CurtainSubsystem
// Size: 0x140 (Inherited: 0x30)
struct UCurtainSubsystem : UGameInstanceSubsystem {
	char pad_30[0x8]; // 0x30(0x08)
	struct UObject* CurtainWidgetClass; // 0x38(0x08)
	struct FMulticastInlineDelegate OnCurtainLowered; // 0x40(0x10)
	struct FMulticastInlineDelegate OnCurtainRaised; // 0x50(0x10)
	struct FMulticastInlineDelegate OnLienholdersChanged; // 0x60(0x10)
	struct FMulticastInlineDelegate OnCurtainStageOptionsChanged; // 0x70(0x10)
	char pad_80[0xa8]; // 0x80(0xa8)
	struct UUserWidget* CurtainWidget; // 0x128(0x08)
	char pad_130[0x10]; // 0x130(0x10)

	void LowerCurtain(struct UObject* WhosAsking, struct FName WhatsYourName); // Function UtilitiesRuntime.CurtainSubsystem.LowerCurtain // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c070
	bool IsCurtainDown(struct UObject* WhosAsking); // Function UtilitiesRuntime.CurtainSubsystem.IsCurtainDown // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x5f7b8d0
	struct FString GetLienholderNames(); // Function UtilitiesRuntime.CurtainSubsystem.GetLienholderNames // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x5f79920
};

// Class UtilitiesRuntime.CustomInterp
// Size: 0x28 (Inherited: 0x28)
struct UCustomInterp : UObject {
};

// Class UtilitiesRuntime.HandleGenerator
// Size: 0x78 (Inherited: 0x28)
struct UHandleGenerator : UObject {
	struct TMap<uint32_t, struct UHandleLinkInfo*> m_linkInfoMap; // 0x28(0x50)
};

// Class UtilitiesRuntime.HandleLink
// Size: 0x48 (Inherited: 0x28)
struct UHandleLink : UObject {
	char pad_28[0x10]; // 0x28(0x10)
	struct UObject* m_pObject; // 0x38(0x08)
	char pad_40[0x8]; // 0x40(0x08)
};

// Class UtilitiesRuntime.HandleLinkInfo
// Size: 0x98 (Inherited: 0x28)
struct UHandleLinkInfo : UObject {
	char pad_28[0x18]; // 0x28(0x18)
	struct TMap<uint32_t, struct UHandleLink*> m_handleToLinkMap; // 0x40(0x50)
	char pad_90[0x8]; // 0x90(0x08)
};

// Class UtilitiesRuntime.IconEditorFunctionLibrary
// Size: 0x28 (Inherited: 0x28)
struct UIconEditorFunctionLibrary : UBlueprintFunctionLibrary {

	void UpdateIconTableRow(struct UDataTable* Table, struct FName RowName, struct FIconInfo& IconInfo, bool bSave); // Function UtilitiesRuntime.IconEditorFunctionLibrary.UpdateIconTableRow // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7d2c0
	void SaveImageFromRenderTargets(struct FName Name, struct UTextureRenderTarget2D* ColorTextureRenderTarget, int32_t DownResFactor); // Function UtilitiesRuntime.IconEditorFunctionLibrary.SaveImageFromRenderTargets // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c7e0
	struct TArray<struct UAnimSequence*> GetAnimationsForSkeleton(struct USkeleton* Skeleton); // Function UtilitiesRuntime.IconEditorFunctionLibrary.GetAnimationsForSkeleton // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f79100
	struct UTexture2D* CreateTextureFromRenderTargets(struct UTextureRenderTarget2D* ColorTextureRenderTarget, struct FString PackageName, int32_t DownResFactor, struct UTextureRenderTarget2D* AlphaTextureRenderTarget); // Function UtilitiesRuntime.IconEditorFunctionLibrary.CreateTextureFromRenderTargets // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f782a0
};

// Class UtilitiesRuntime.KeyboardTrigger
// Size: 0x30 (Inherited: 0x28)
struct UKeyboardTrigger : UObject {
	char pad_28[0x8]; // 0x28(0x08)
};

// Class UtilitiesRuntime.LoadComplete
// Size: 0x30 (Inherited: 0x28)
struct ULoadComplete : UObject {
	char pad_28[0x8]; // 0x28(0x08)

	void OnLoadCompleteCallback(); // Function UtilitiesRuntime.LoadComplete.OnLoadCompleteCallback // (Final|Native|Public) // @ game+0x5f7c150
};

// Class UtilitiesRuntime.ManagedCharacterComponent
// Size: 0x3b8 (Inherited: 0x178)
struct UManagedCharacterComponent : UManagedStateComponent {
	char pad_178[0x240]; // 0x178(0x240)

	void StartSettingMovementMode(enum class EMovementMode InMovementMode, enum class EManagedMovementModePriority Priority, struct UObject* Provider); // Function UtilitiesRuntime.ManagedCharacterComponent.StartSettingMovementMode // (Final|Native|Public|BlueprintCallable) // @ game+0x5f7d1b0
	void SetStartFacialEmotionWithTags(enum class EFacialEmotion Emotion, struct UObject* Provider, float Transition, enum class EManagedFacialEmotionPriority ManagedFacialEmotionPriority, struct FGameplayTagContainer AnimTags); // Function UtilitiesRuntime.ManagedCharacterComponent.SetStartFacialEmotionWithTags // (Final|Native|Public|BlueprintCallable) // @ game+0x5f7ccb0
	void SetStartFacialEmotion(enum class EFacialEmotion Emotion, struct UObject* Provider, float Transition, enum class EManagedFacialEmotionPriority ManagedFacialEmotionPriority); // Function UtilitiesRuntime.ManagedCharacterComponent.SetStartFacialEmotion // (Final|Native|Public|BlueprintCallable) // @ game+0x5f7cb50
	void SetFinishFacialEmotion(struct UObject* Provider, enum class EManagedFacialEmotionPriority ManagedFacialEmotionPriority); // Function UtilitiesRuntime.ManagedCharacterComponent.SetFinishFacialEmotion // (Final|Native|Public|BlueprintCallable) // @ game+0x5f7c9b0
	void SetDefaultFacialEmotion(enum class EFacialEmotion Emotion, float Transition); // Function UtilitiesRuntime.ManagedCharacterComponent.SetDefaultFacialEmotion // (Final|Native|Public|BlueprintCallable) // @ game+0x5f7c8e0
	void FinishSettingMovementMode(enum class EManagedMovementModePriority Priority, struct UObject* Provider); // Function UtilitiesRuntime.ManagedCharacterComponent.FinishSettingMovementMode // (Final|Native|Public|BlueprintCallable) // @ game+0x5f78950
};

// Class UtilitiesRuntime.ManagedStateComponent
// Size: 0x178 (Inherited: 0xd0)
struct UManagedStateComponent : UActorComponent {
	char pad_D0[0xa8]; // 0xd0(0xa8)

	void BP_TryFinishSettingHiddenUnprioritized(struct AActor* Actor, struct UObject* Provider); // Function UtilitiesRuntime.ManagedStateComponent.BP_TryFinishSettingHiddenUnprioritized // (Final|Native|Static|Private|BlueprintCallable) // @ game+0x5f77d10
	void BP_StartSettingHiddenUnprioritized(struct AActor* Actor, bool IsHidden, struct UObject* Provider); // Function UtilitiesRuntime.ManagedStateComponent.BP_StartSettingHiddenUnprioritized // (Final|Native|Static|Private|BlueprintCallable) // @ game+0x5f77f30
	void BP_StartSettingHiddenPrioritized(struct AActor* Actor, bool IsHidden, enum class EManagedVisibilityPriority Priority, struct UObject* Provider); // Function UtilitiesRuntime.ManagedStateComponent.BP_StartSettingHiddenPrioritized // (Final|Native|Static|Private|BlueprintCallable) // @ game+0x5f77dd0
	void BP_FinishSettingHiddenUnprioritized(struct AActor* Actor, struct UObject* Provider); // Function UtilitiesRuntime.ManagedStateComponent.BP_FinishSettingHiddenUnprioritized // (Final|Native|Static|Private|BlueprintCallable) // @ game+0x5f77d10
	void BP_FinishSettingHiddenPrioritized(struct AActor* Actor, enum class EManagedVisibilityPriority Priority, struct UObject* Provider); // Function UtilitiesRuntime.ManagedStateComponent.BP_FinishSettingHiddenPrioritized // (Final|Native|Static|Private|BlueprintCallable) // @ game+0x5f77c10
};

// Class UtilitiesRuntime.PreferredNavDataPathFollowingComponent
// Size: 0x2a0 (Inherited: 0x270)
struct UPreferredNavDataPathFollowingComponent : UPathFollowingComponent {
	struct FSoftClassPath PreferredNavData; // 0x270(0x18)
	struct FSoftClassPath ReplacedNavData; // 0x288(0x18)
};

// Class UtilitiesRuntime.PulldownMenu
// Size: 0xe28 (Inherited: 0xe00)
struct UPulldownMenu : UComboBoxString {
	bool LockPulldownWidth; // 0xe00(0x01)
	char pad_E01[0x27]; // 0xe01(0x27)
};

// Class UtilitiesRuntime.RaiseCurtainAction
// Size: 0x50 (Inherited: 0x30)
struct URaiseCurtainAction : UBlueprintAsyncActionBase {
	struct FMulticastInlineDelegate CurtainRaised; // 0x30(0x10)
	struct UCurtainSubsystem* CurtainSubsystem; // 0x40(0x08)
	struct UObject* WhosAsking; // 0x48(0x08)

	struct URaiseCurtainAction* RaiseCurtain(struct UObject* WhosAsking); // Function UtilitiesRuntime.RaiseCurtainAction.RaiseCurtain // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c3f0
	void OnCurtainRaised(); // Function UtilitiesRuntime.RaiseCurtainAction.OnCurtainRaised // (Final|Native|Private) // @ game+0x5f7c130
};

// Class UtilitiesRuntime.SplineHelper
// Size: 0x28 (Inherited: 0x28)
struct USplineHelper : UObject {

	bool IsLocationCloseEnoughToSplineAtDistance(struct USplineComponent* SplineComponent, float DistanceAlongSpline, struct FVector TestLocation, float DistanceRange, bool bDebug); // Function UtilitiesRuntime.SplineHelper.IsLocationCloseEnoughToSplineAtDistance // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x5f7b960
	float GetDistanceAlongSplineFromWorldLocation(struct USplineComponent* SplineComponent, struct FVector Location, bool& bFound); // Function UtilitiesRuntime.SplineHelper.GetDistanceAlongSplineFromWorldLocation // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f795d0
};

// Class UtilitiesRuntime.StaticBP_ActorReferenceHelper
// Size: 0x28 (Inherited: 0x28)
struct UStaticBP_ActorReferenceHelper : UBlueprintFunctionLibrary {

	bool GetActorFromReference(struct UObject* WorldContext, struct FWorldActorReference ActorReference, struct AActor*& Actor); // Function UtilitiesRuntime.StaticBP_ActorReferenceHelper.GetActorFromReference // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x5f78f90
};

// Class UtilitiesRuntime.VariantMap
// Size: 0x80 (Inherited: 0x28)
struct UVariantMap : UObject {
	char pad_28[0x58]; // 0x28(0x58)

	bool VariantExists_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name); // Function UtilitiesRuntime.VariantMap.VariantExists_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7d510
	bool VariantExists(struct FName Name); // Function UtilitiesRuntime.VariantMap.VariantExists // (Final|Native|Public|BlueprintCallable) // @ game+0x5f7d470
	struct UVariantMap* RetrieveVariantMap(struct FVariantMapHandle VarMapHandle); // Function UtilitiesRuntime.VariantMap.RetrieveVariantMap // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f7c740
	struct FName GetVariantName_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FName DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantName_FromHandle // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7b5b0
	struct FName GetVariantName(struct FName Name, struct FName DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantName // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7b480
	int32_t GetVariantInt32_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, int32_t DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantInt32_FromHandle // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7b2e0
	int32_t GetVariantInt32(struct FName Name, int32_t DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantInt32 // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7b1c0
	struct FVector GetVariantFVector_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FVector DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFVector_FromHandle // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f7ad20
	struct FVector2D GetVariantFVector2D_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FVector2D DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFVector2D_FromHandle // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f7aa00
	struct FVector2D GetVariantFVector2D(struct FName Name, struct FVector2D DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFVector2D // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f7a8d0
	struct FVector GetVariantFVector(struct FName Name, struct FVector DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFVector // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f7abc0
	struct FTransform GetVariantFTransform_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FTransform DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFTransform_FromHandle // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f7a690
	struct FTransform GetVariantFTransform(struct FName Name, struct FTransform DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFTransform // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f7a500
	struct FString GetVariantFString_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FString DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFString_FromHandle // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7a2a0
	struct FString GetVariantFString(struct FName Name, struct FString DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFString // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7a0c0
	struct FRotator GetVariantFRotator_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FRotator DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFRotator_FromHandle // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f79ee0
	struct FRotator GetVariantFRotator(struct FName Name, struct FRotator DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFRotator // (Final|Native|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x5f79d80
	float GetVariantFloat_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, float DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFloat_FromHandle // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7b020
	float GetVariantFloat(struct FName Name, float DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantFloat // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x5f7af00
	bool GetVariantBool_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, bool DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantBool_FromHandle // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x5f79be0
	bool GetVariantBool(struct FName Name, bool DefaultValue, bool& bFound); // Function UtilitiesRuntime.VariantMap.GetVariantBool // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x5f79ac0
	struct FVariantMapHandle GetHandle_FromObject(struct UObject* InObject); // Function UtilitiesRuntime.VariantMap.GetHandle_FromObject // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f79700
	struct FVariantMapHandle GetHandle(); // Function UtilitiesRuntime.VariantMap.GetHandle // (Final|Native|Public|BlueprintCallable) // @ game+0x1a7fc90
	struct FVariantMapHandle DuplicateVariantMap(struct FVariantMapHandle VarMapHandle, bool bDestroy); // Function UtilitiesRuntime.VariantMap.DuplicateVariantMap // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78540
	struct FVariantMapHandle DestroyVariantMap(struct FVariantMapHandle VarMapHandle); // Function UtilitiesRuntime.VariantMap.DestroyVariantMap // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78460
	struct FVariantMapHandle CreateVariantMap(); // Function UtilitiesRuntime.VariantMap.CreateVariantMap // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78430
	void AddVariantName_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FName Value); // Function UtilitiesRuntime.VariantMap.AddVariantName_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f77ad0
	void AddVariantName(struct FName Name, struct FName Value); // Function UtilitiesRuntime.VariantMap.AddVariantName // (Final|Native|Public|BlueprintCallable) // @ game+0x5f77a00
	void AddVariantInt32_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, int32_t Value); // Function UtilitiesRuntime.VariantMap.AddVariantInt32_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f778d0
	void AddVariantInt32(struct FName Name, int32_t Value); // Function UtilitiesRuntime.VariantMap.AddVariantInt32 // (Final|Native|Public|BlueprintCallable) // @ game+0x5f77800
	void AddVariantFVector_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FVector Value); // Function UtilitiesRuntime.VariantMap.AddVariantFVector_FromHandle // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x5f774a0
	void AddVariantFVector2D_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FVector2D Value); // Function UtilitiesRuntime.VariantMap.AddVariantFVector2D_FromHandle // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x5f77290
	void AddVariantFVector2D(struct FName Name, struct FVector2D Value); // Function UtilitiesRuntime.VariantMap.AddVariantFVector2D // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x5f771c0
	void AddVariantFVector(struct FName Name, struct FVector Value); // Function UtilitiesRuntime.VariantMap.AddVariantFVector // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x5f773c0
	void AddVariantFTransform_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FTransform Value); // Function UtilitiesRuntime.VariantMap.AddVariantFTransform_FromHandle // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x5f77000
	void AddVariantFTransform(struct FName Name, struct FTransform Value); // Function UtilitiesRuntime.VariantMap.AddVariantFTransform // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x5f76ec0
	void AddVariantFString_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FString Value); // Function UtilitiesRuntime.VariantMap.AddVariantFString_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f76d10
	void AddVariantFString(struct FName Name, struct FString Value); // Function UtilitiesRuntime.VariantMap.AddVariantFString // (Final|Native|Public|BlueprintCallable) // @ game+0x5f76bc0
	void AddVariantFRotator_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, struct FRotator Value); // Function UtilitiesRuntime.VariantMap.AddVariantFRotator_FromHandle // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x5f76a70
	void AddVariantFRotator(struct FName Name, struct FRotator Value); // Function UtilitiesRuntime.VariantMap.AddVariantFRotator // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x5f76990
	void AddVariantFloat_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, float Value); // Function UtilitiesRuntime.VariantMap.AddVariantFloat_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f776c0
	void AddVariantFloat(struct FName Name, float Value); // Function UtilitiesRuntime.VariantMap.AddVariantFloat // (Final|Native|Public|BlueprintCallable) // @ game+0x5f775f0
	void AddVariantBool_FromHandle(struct FVariantMapHandle VarMapHandle, struct FName Name, bool Value); // Function UtilitiesRuntime.VariantMap.AddVariantBool_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f76850
	void AddVariantBool(struct FName Name, bool Value); // Function UtilitiesRuntime.VariantMap.AddVariantBool // (Final|Native|Public|BlueprintCallable) // @ game+0x5f76780
	void AbsorbVariantMap_FromHandle(struct FVariantMapHandle MasterVarMapHandle, struct FVariantMapHandle VarMapHandleToAbsorb); // Function UtilitiesRuntime.VariantMap.AbsorbVariantMap_FromHandle // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f766c0
	void AbsorbVariantMap(struct UVariantMap* VarMapHandleToAbsorb); // Function UtilitiesRuntime.VariantMap.AbsorbVariantMap // (Final|Native|Public|BlueprintCallable) // @ game+0x5f763c0
};

// Class UtilitiesRuntime.WizardWordsFunctionLibrary
// Size: 0x28 (Inherited: 0x28)
struct UWizardWordsFunctionLibrary : UBlueprintFunctionLibrary {

	struct FString EncryptString(struct FString Word); // Function UtilitiesRuntime.WizardWordsFunctionLibrary.EncryptString // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x5f78650
};

