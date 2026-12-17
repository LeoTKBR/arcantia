// Class NiagaraHelpers.Interface_NiagaraHelpersInitializer
// Size: 0x28 (Inherited: 0x28)
struct UInterface_NiagaraHelpersInitializer : UInterface {
};

// Class NiagaraHelpers.NiagaraDataInterfaceAkEvent
// Size: 0x50 (Inherited: 0x38)
struct UNiagaraDataInterfaceAkEvent : UNiagaraDataInterface {
	struct UAkAudioEvent* AkAudioEvent; // 0x38(0x08)
	struct FName EventName; // 0x40(0x08)
	struct FName AttachPointName; // 0x48(0x08)
};

// Class NiagaraHelpers.NiagaraDataInterfaceAkEventPerParticle
// Size: 0x48 (Inherited: 0x38)
struct UNiagaraDataInterfaceAkEventPerParticle : UNiagaraDataInterface {
	struct TArray<struct FNiagaraDataInterfaceAkEventInfo> Events; // 0x38(0x10)
};

// Class NiagaraHelpers.NiagaraDataInterfaceAkRTPC
// Size: 0x48 (Inherited: 0x38)
struct UNiagaraDataInterfaceAkRTPC : UNiagaraDataInterface {
	struct TArray<struct FName> RTPCs; // 0x38(0x10)
};

// Class NiagaraHelpers.NiagaraDataInterfaceInsideAndWind
// Size: 0x38 (Inherited: 0x38)
struct UNiagaraDataInterfaceInsideAndWind : UNiagaraDataInterface {
};

// Class NiagaraHelpers.NiagaraHelpers
// Size: 0x28 (Inherited: 0x28)
struct UNiagaraHelpers : UBlueprintFunctionLibrary {

	void SpawnSystemOnStaticMeshes(struct AActor* Actor, struct UNiagaraSystem* NiagaraSystem, struct FNiagaraSystemSpawnMultiStaticInfo SpawnInfo, struct FNiagaraHelpersPrimFilter Filter, struct TArray<struct UNiagaraComponent*>& NiagaraComponents); // Function NiagaraHelpers.NiagaraHelpers.SpawnSystemOnStaticMeshes // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1d989b0
	void SpawnSystemOnSkeletalMeshes(struct AActor* Actor, struct UNiagaraSystem* NiagaraSystem, struct FNiagaraSystemSpawnMultiSkeletalInfo SpawnInfo, struct FNiagaraHelpersPrimFilter Filter, struct TArray<struct UNiagaraComponent*>& NiagaraComponents); // Function NiagaraHelpers.NiagaraHelpers.SpawnSystemOnSkeletalMeshes // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1d98610
	void SpawnSystemOnPrimitives(struct AActor* Actor, struct UNiagaraSystem* NiagaraSystem, struct FNiagaraSystemSpawnAttachedInfo SpawnInfo, struct FNiagaraHelpersPrimFilter Filter, struct TArray<struct UNiagaraComponent*>& NiagaraComponents); // Function NiagaraHelpers.NiagaraHelpers.SpawnSystemOnPrimitives // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1d982f0
	void SpawnInWorld(struct UObject* WorldContextObject, struct UNiagaraSystem* NiagaraSystem, struct FNiagaraSystemSpawnInfo SpawnInfo, struct UNiagaraComponent*& NiagaraComponent); // Function NiagaraHelpers.NiagaraHelpers.SpawnInWorld // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1d97f70
	void SpawnAttachedActor(struct AActor* Actor, struct UNiagaraSystem* NiagaraSystem, struct FNiagaraSystemSpawnAttachedPointInfo SpawnInfo, struct UNiagaraComponent*& NiagaraComponent); // Function NiagaraHelpers.NiagaraHelpers.SpawnAttachedActor // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1d97870
	void SpawnAttached(struct USceneComponent* SceneComponent, struct UNiagaraSystem* NiagaraSystem, struct FNiagaraSystemSpawnAttachedPointInfo SpawnInfo, struct UNiagaraComponent*& NiagaraComponent); // Function NiagaraHelpers.NiagaraHelpers.SpawnAttached // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x1d975f0
	void NPCSetParameterVector(struct UNiagaraParameterCollectionInstance* npci, struct FString ParamName, struct FVector Value); // Function NiagaraHelpers.NiagaraHelpers.NPCSetParameterVector // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x1d97460
	void NPCSetParameterFloat(struct UNiagaraParameterCollectionInstance* npci, struct FString ParamName, float Value); // Function NiagaraHelpers.NiagaraHelpers.NPCSetParameterFloat // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1d97300
	void NPCSetParameterColor(struct UNiagaraParameterCollectionInstance* npci, struct FString ParamName, struct FLinearColor Value); // Function NiagaraHelpers.NiagaraHelpers.NPCSetParameterColor // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x1d97190
	struct FNiagaraHelpersPrimFilter MakePrimFilterPrimitives(enum class ENiagaraHelpersPrimRule Rule, struct TArray<struct UPrimitiveComponent*> Primitives, enum class ENiagaraHelpersPrimMatchMode MatchMode); // Function NiagaraHelpers.NiagaraHelpers.MakePrimFilterPrimitives // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x1d965c0
	struct FNiagaraHelpersPrimFilter MakePrimFilterPrimitive(enum class ENiagaraHelpersPrimRule Rule, struct UPrimitiveComponent* Primitive, enum class ENiagaraHelpersPrimMatchMode MatchMode); // Function NiagaraHelpers.NiagaraHelpers.MakePrimFilterPrimitive // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x1d96400
	struct FNiagaraHelpersPrimFilter MakePrimFilterNames(enum class ENiagaraHelpersPrimRule Rule, struct TArray<struct FName> Primitives, enum class ENiagaraHelpersPrimMatchMode MatchMode); // Function NiagaraHelpers.NiagaraHelpers.MakePrimFilterNames // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x1d961d0
	struct FNiagaraHelpersPrimFilter MakePrimFilterName(enum class ENiagaraHelpersPrimRule Rule, struct FName Primitive, enum class ENiagaraHelpersPrimMatchMode MatchMode); // Function NiagaraHelpers.NiagaraHelpers.MakePrimFilterName // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x1d96020
	void GetEmitterNames(struct UNiagaraSystem* NiagaraSystem, struct TArray<struct FName>& emitterNames, bool includeHidden); // Function NiagaraHelpers.NiagaraHelpers.GetEmitterNames // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95ef0
	void ComputeComponentBoundsMeasure(struct TArray<struct USceneComponent*> Components, enum class ENiagaraSpawnBoundsMethod Method, float& Measure, float LinearPower); // Function NiagaraHelpers.NiagaraHelpers.ComputeComponentBoundsMeasure // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95d40
	void ComputeActorStaticMeshBoundsMeasure(struct AActor* Actor, enum class ENiagaraSpawnBoundsMethod Method, float& Measure, float LinearPower); // Function NiagaraHelpers.NiagaraHelpers.ComputeActorStaticMeshBoundsMeasure // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95be0
	void ComputeActorSkeletalMeshBoundsMeasure(struct AActor* Actor, enum class ENiagaraSpawnBoundsMethod Method, float& Measure, float LinearPower); // Function NiagaraHelpers.NiagaraHelpers.ComputeActorSkeletalMeshBoundsMeasure // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95a80
	void ComputeActorPrimitiveBoundsMeasure(struct AActor* Actor, enum class ENiagaraSpawnBoundsMethod Method, float& Measure, float LinearPower); // Function NiagaraHelpers.NiagaraHelpers.ComputeActorPrimitiveBoundsMeasure // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95920
	void ComputeActorMeshBoundsMeasure(struct AActor* Actor, enum class ENiagaraSpawnBoundsMethod Method, float& Measure, float LinearPower); // Function NiagaraHelpers.NiagaraHelpers.ComputeActorMeshBoundsMeasure // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d957c0
	void ActorFindSocketOnComponent(struct AActor* Actor, struct FName SocketName, struct USceneComponent*& ComponentWithSocket, bool bDeepSearchComponents); // Function NiagaraHelpers.NiagaraHelpers.ActorFindSocketOnComponent // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95660
	void ActorFindBoneOrSocketOnComponent(struct AActor* Actor, struct FName BoneOrSocketName, struct USceneComponent*& ComponentWithBoneOrSocket, int32_t& BoneIndex, bool bDeepSearchComponents); // Function NiagaraHelpers.NiagaraHelpers.ActorFindBoneOrSocketOnComponent // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d954a0
	void ActorFindBoneOnComponent(struct AActor* Actor, struct FName BoneName, struct USkinnedMeshComponent*& ComponentWithBone, int32_t& BoneIndex, bool bDeepSearchComponents); // Function NiagaraHelpers.NiagaraHelpers.ActorFindBoneOnComponent // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d952e0
	void ActorBestDefaultAttachComponent(struct AActor* Actor, struct USceneComponent*& AttachComponent); // Function NiagaraHelpers.NiagaraHelpers.ActorBestDefaultAttachComponent // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1d95210
};

// Class NiagaraHelpers.NiagaraHelpersFullVariableListCacheEntry
// Size: 0x2b0 (Inherited: 0x28)
struct UNiagaraHelpersFullVariableListCacheEntry : UObject {
	struct UNiagaraSystem* System; // 0x28(0x08)
	struct FNiagaraHelpersFullVariableList FullVariableList; // 0x30(0x270)
	struct FDateTime CacheTime; // 0x2a0(0x08)
	bool bHaveSetupVariables; // 0x2a8(0x01)
	char pad_2A9[0x7]; // 0x2a9(0x07)
};

// Class NiagaraHelpers.NiagaraHelpersFullVariableListCacheEntryDynamic
// Size: 0x2c0 (Inherited: 0x2b0)
struct UNiagaraHelpersFullVariableListCacheEntryDynamic : UNiagaraHelpersFullVariableListCacheEntry {
	struct UNiagaraComponent* ProbeComponent; // 0x2b0(0x08)
	char pad_2B8[0x8]; // 0x2b8(0x08)

	void OnFinished(); // Function NiagaraHelpers.NiagaraHelpersFullVariableListCacheEntryDynamic.OnFinished // (Final|Native|Protected) // @ game+0x1d975d0
};

// Class NiagaraHelpers.NiagaraHelpersFullVariableListCacheEntryStatic
// Size: 0x2b0 (Inherited: 0x2b0)
struct UNiagaraHelpersFullVariableListCacheEntryStatic : UNiagaraHelpersFullVariableListCacheEntry {
};

// Class NiagaraHelpers.NiagaraSystemWithVars
// Size: 0xb0 (Inherited: 0x30)
struct UNiagaraSystemWithVars : UDataAsset {
	char pad_30[0x8]; // 0x30(0x08)
	struct UNiagaraSystem* NiagaraSystem; // 0x38(0x08)
	struct FNiagaraHelpersInitializers Overrides; // 0x40(0x70)

	void SpawnInWorldWithVars(struct UObject* WorldContextObject, struct FNiagaraSystemSpawnInfo SpawnInfo, struct UNiagaraComponent*& NiagaraComponent); // Function NiagaraHelpers.NiagaraSystemWithVars.SpawnInWorldWithVars // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1d98150
	void SpawnAttachedWithVars(struct USceneComponent* SceneComponent, struct FNiagaraSystemSpawnAttachedPointInfo SpawnInfo, struct UNiagaraComponent*& NiagaraComponent); // Function NiagaraHelpers.NiagaraSystemWithVars.SpawnAttachedWithVars // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1d97d30
	void SpawnAttachedActorWithVars(struct AActor* Actor, struct FNiagaraSystemSpawnAttachedPointInfo SpawnInfo, struct UNiagaraComponent*& NiagaraComponent); // Function NiagaraHelpers.NiagaraSystemWithVars.SpawnAttachedActorWithVars // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1d97af0
	void RefreshDefaults(); // Function NiagaraHelpers.NiagaraSystemWithVars.RefreshDefaults // (Final|Native|Public) // @ game+0x10f9230
	void MultiSpawnOnStaticMeshesWithVars(struct AActor* Actor, struct FNiagaraSystemSpawnMultiStaticInfo SpawnInfo, struct FNiagaraHelpersPrimFilter Filter, struct TArray<struct UNiagaraComponent*>& NiagaraComponents); // Function NiagaraHelpers.NiagaraSystemWithVars.MultiSpawnOnStaticMeshesWithVars // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1d96e30
	void MultiSpawnOnSkeletalMeshesWithVars(struct AActor* Actor, struct FNiagaraSystemSpawnMultiSkeletalInfo SpawnInfo, struct FNiagaraHelpersPrimFilter Filter, struct TArray<struct UNiagaraComponent*>& NiagaraComponents); // Function NiagaraHelpers.NiagaraSystemWithVars.MultiSpawnOnSkeletalMeshesWithVars // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1d96ad0
	void MultiSpawnOnPrimitivesWithVars(struct AActor* Actor, struct FNiagaraSystemSpawnAttachedInfo SpawnInfo, struct FNiagaraHelpersPrimFilter Filter, struct TArray<struct UNiagaraComponent*>& NiagaraComponents); // Function NiagaraHelpers.NiagaraSystemWithVars.MultiSpawnOnPrimitivesWithVars // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1d967f0
	void ClearOverrides(); // Function NiagaraHelpers.NiagaraSystemWithVars.ClearOverrides // (Final|Native|Public) // @ game+0x10f9230
};

