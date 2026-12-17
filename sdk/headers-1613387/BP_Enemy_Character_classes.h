// BlueprintGeneratedClass BP_Enemy_Character.BP_Enemy_Character_C
// Size: 0x26b0 (Inherited: 0x24b0)
struct ABP_Enemy_Character_C : AEnemy_Character {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x24b0(0x08)
	struct UWaterInteractionComponent* WaterInteraction; // 0x24b8(0x08)
	struct UDynamicBranchComponent* DynamicBranch; // 0x24c0(0x08)
	struct ULootDropComponent* LootDrop; // 0x24c8(0x08)
	struct UBP_EnemyAI_C* BP_EnemyAI; // 0x24d0(0x08)
	struct FMulticastInlineDelegate OnDeath; // 0x24d8(0x10)
	struct FMulticastInlineDelegate OnZeroHealth; // 0x24e8(0x10)
	struct FMulticastInlineDelegate OnSpawnFinished; // 0x24f8(0x10)
	struct UAkAudioEvent* DeathDissolveAudioEvent; // 0x2508(0x08)
	struct TArray<struct UParticleSystemComponent*> DeathDissolveEmitters; // 0x2510(0x10)
	float ParticleFxContainerLifetime; // 0x2520(0x04)
	char pad_2524[0x4]; // 0x2524(0x04)
	struct UObject* DeathDissolveSkinFx; // 0x2528(0x08)
	struct UParticleSystem* DeathDissolveFlash; // 0x2530(0x08)
	struct UNiagaraSystem* DeathDissolveSparks; // 0x2538(0x08)
	struct UNiagaraSystem* DeathDissolveSparksBones; // 0x2540(0x08)
	struct UObject* ParticleFxContainerClass; // 0x2548(0x08)
	struct FTransform DefaultTransform; // 0x2550(0x30)
	struct UObject* DeathExplodeSkinFx; // 0x2580(0x08)
	struct UNiagaraSystem* DeathExplodeSparksBones; // 0x2588(0x08)
	struct UNiagaraSystem* DeathExplodeSparks; // 0x2590(0x08)
	struct UParticleSystem* DeathExplodeFlash; // 0x2598(0x08)
	struct UNiagaraSystem* DeathDissolveShapeFX; // 0x25a0(0x08)
	struct TArray<struct UNiagaraComponent*> DeathDissolveSystems; // 0x25a8(0x10)
	struct FMulticastInlineDelegate OnCharacterHitBySpell; // 0x25b8(0x10)
	struct UParticleSystem* CompanionCombatAUXFX; // 0x25c8(0x08)
	struct UParticleSystemComponent* CompanionCombatAUXEmitter; // 0x25d0(0x08)
	struct UObject* Protego Skin Fx Strong; // 0x25d8(0x08)
	struct FMaterialSwapParameters Parameter Values; // 0x25e0(0x50)
	struct FMaterialSwapParameters Parameter Values_0; // 0x2630(0x50)
	struct FMaterialSwapScalarParameter NewVar_0; // 0x2680(0x0c)
	char pad_268C[0x4]; // 0x268c(0x04)
	struct USkeletalMeshComponent* Mesh_0; // 0x2690(0x08)
	struct UNiagaraSystem* DeathDisintegrationVFX; // 0x2698(0x08)
	int32_t Death_customStencilValue; // 0x26a0(0x04)
	char pad_26A4[0x4]; // 0x26a4(0x04)
	struct UObject* SplineSpawnActorClass; // 0x26a8(0x08)

	bool DisallowArrestoMomentum(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowArrestoMomentum // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	struct AActor* Disarm(struct AActor* Instigator, struct FVector HitDirection, float ScaleDisarmForce); // Function BP_Enemy_Character.BP_Enemy_Character_C.Disarm // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	struct AEnemy_SplineSpawnActor* SpawnSplineSpawnActor(struct FTransform SpawnTransform, struct FEnemy_SplineSpawnActorData& Data); // Function BP_Enemy_Character.BP_Enemy_Character_C.SpawnSplineSpawnActor // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	struct AEnemy_ApparateActor* SpawnApparateActor(struct FTransform SpawnTransform, struct FEnemy_ApparateActorData& Data); // Function BP_Enemy_Character.BP_Enemy_Character_C.SpawnApparateActor // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DescendoStart(struct ASpellTool* SpellTool, struct AActor* Instigator, struct FVector Velocity); // Function BP_Enemy_Character.BP_Enemy_Character_C.DescendoStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DisallowDescendo(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowDescendo // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool ExpulsoStart(struct AActor* Instigator, struct FVector Location); // Function BP_Enemy_Character.BP_Enemy_Character_C.ExpulsoStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DisallowAccio(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowAccio // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DisallowDepulso(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowDepulso // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DisallowFlipendo(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowFlipendo // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DisallowLevioso(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowLevioso // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DisallowWingardium(); // Function BP_Enemy_Character.BP_Enemy_Character_C.DisallowWingardium // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool LeviosoChargedStart(struct ASpellTool* SpellTool, struct AActor* Instigator, struct FVector Location, struct FVector Velocity, bool InitiatedByPlayer, struct FGameplayTagContainer Impact, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct FVector& ImpactDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.LeviosoChargedStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool AccioStart(struct ASpellTool* SpellTool, struct AActor* Instigator, struct FVector Velocity, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct FVector& ImpactDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.AccioStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool DepulsoStart(struct ASpellTool* SpellTool, struct AActor* Instigator, struct FVector Location); // Function BP_Enemy_Character.BP_Enemy_Character_C.DepulsoStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool FlipendoStart(struct ASpellTool* SpellTool, struct AActor* Instigator, struct FVector Location); // Function BP_Enemy_Character.BP_Enemy_Character_C.FlipendoStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool LeviosoStart(struct AActor* Instigator, struct FVector Location, struct FGameplayTagContainer Impact, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, bool InitiatedByPlayer, bool& OverrideEffects); // Function BP_Enemy_Character.BP_Enemy_Character_C.LeviosoStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool WingardiumStart(struct ASpellTool* SpellTool, struct AActor* Instigator); // Function BP_Enemy_Character.BP_Enemy_Character_C.WingardiumStart // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool StartFreeze(struct AActor* Instigator, float Amount); // Function BP_Enemy_Character.BP_Enemy_Character_C.StartFreeze // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool NearDeathKneeling(float DamageAmount, struct AActor* Instigator, struct FGameplayTagContainer MunitionTagContainer, struct FVector Velocity); // Function BP_Enemy_Character.BP_Enemy_Character_C.NearDeathKneeling // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool Damaged(float DamageAmount, struct FVector HitLocation, struct FVector HitDirection, struct UPrimitiveComponent* PrimComp, struct FGameplayTagContainer MunitionTagContainer, struct AActor* Instigator, struct FVector Velocity); // Function BP_Enemy_Character.BP_Enemy_Character_C.Damaged // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	bool Destroyed(float DamageAmount, struct AActor* Instigator, struct FGameplayTagContainer MunitionTagContainer, struct FVector Velocity); // Function BP_Enemy_Character.BP_Enemy_Character_C.Destroyed // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void DiseminateSpawnData(struct UEnemyAISpawnData* SpawnData); // Function BP_Enemy_Character.BP_Enemy_Character_C.DiseminateSpawnData // (Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnFlipendoThrow(struct ASpellTool* SpellTool, struct FVector ThrowDirection, struct FVector ThrowVelocity, struct FVector AngularVelocity, struct FVector Target, struct AActor* Instigator, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct FGameplayTagContainer Impact); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnFlipendoThrow // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnLeviosoEnd(struct AActor* Instigator, bool InitiatedByPlayer); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnLeviosoEnd // (Event|Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnLeviosoFailed(bool InitiatedByPlayer); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnLeviosoFailed // (Event|Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnWingardiumEnd(struct AActor* Instigator); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnWingardiumEnd // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnWingardiumFailed(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnWingardiumFailed // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnWingardiumGhostStart(struct ASpellTool* SpellTool, struct AActor* Instigator, struct TArray<struct UInteractionArchitectAsset*>& DataAssets); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnWingardiumGhostStart // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnAttemptToFreeze(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAttemptToFreeze // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnFailedToFreeze(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnFailedToFreeze // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnThaw(struct AActor* Instigator); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnThaw // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnAttemptToHeal(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAttemptToHeal // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnAttemptToRepair(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAttemptToRepair // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnBeginRepairing(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnBeginRepairing // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnCriticalHealthReached(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnCriticalHealthReached // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnDoneRepairing(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnDoneRepairing // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnFailedToBeDamaged(float DamageAmount, struct FVector HitLocation, struct FVector HitDirection, struct UPrimitiveComponent* PrimComp, struct FGameplayTagContainer MunitionTagContainer, struct AActor* Instigator, struct FVector Velocity); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnFailedToBeDamaged // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnFailedToBeDestroyed(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnFailedToBeDestroyed // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnFailedToBeHealed(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnFailedToBeHealed // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnGeometryCollectionCompletelyBroken(struct URepairComponent* RepairComponent, struct UGeometryCollectionComponent* GeometryCollectionComponent, float impulseStr, float Radius, struct FVector HitLocation, struct FVector HitDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnGeometryCollectionCompletelyBroken // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnGeometryCollectionDamaged(struct URepairComponent* RepairComponent, struct UGeometryCollectionComponent* GeometryCollectionComponent, float impulseStr, float Radius, struct FVector HitLocation, struct FVector HitDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnGeometryCollectionDamaged // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnGeometryCollectionSpawned(struct URepairComponent* RepairComponent, struct UGeometryCollectionComponent* GeometryCollectionComponent, float impulseStr, float Radius, struct FVector HitLocation, struct FVector HitDirection, bool bCompletelyBroken); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnGeometryCollectionSpawned // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnHealed(float healAmount, struct UPrimitiveComponent* PrimComp); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnHealed // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveBeginPlay(); // Function BP_Enemy_Character.BP_Enemy_Character_C.ReceiveBeginPlay // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void OnFlipendoFailed(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnFlipendoFailed // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnSpellIneffective(struct AActor* Instigator); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnSpellIneffective // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnSpellTooWeak(struct AActor* Instigator); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnSpellTooWeak // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnSpellEffective(struct AActor* Instigator); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnSpellEffective // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnExpulsoThrow(struct FVector ThrowVelocity, struct FVector Target, struct AActor* Instigator, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct FGameplayTagContainer Impact); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnExpulsoThrow // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnHitBySpell(struct ASpellTool* SpellTool, struct AActor* Instigator, struct USpellToolRecord* SpellToolRecord, struct FName SpellType, struct FHitResult& Hit, struct FVector& ImpactDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnHitBySpell // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnDepulsoThrow(struct ASpellTool* SpellTool, struct FVector ThrowVelocity, struct FVector Target, struct AActor* Instigator, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct FGameplayTagContainer Impact); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnDepulsoThrow // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void AnimEvent(struct FName Name); // Function BP_Enemy_Character.BP_Enemy_Character_C.AnimEvent // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnDepulsoFailed(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnDepulsoFailed // (Event|Public|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnAccioThrow(struct ASpellTool* SpellTool, struct AActor* Instigator, struct FVector ThrowVelocity, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct FGameplayTagContainer Impact); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAccioThrow // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnAccioFailed(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAccioFailed // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void NPC_Health_HUD_Event(struct AActor* Target, float InHealthChange, bool bIndicateHUD); // Function BP_Enemy_Character.BP_Enemy_Character_C.NPC_Health_HUD_Event // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnAccioEnd(struct AActor* Instigator, bool TransitioningToWingardium); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAccioEnd // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void SpawnFinished(struct AActor* pActor); // Function BP_Enemy_Character.BP_Enemy_Character_C.SpawnFinished // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnOverlappedBySpell(struct ASpellTool* SpellTool, struct AActor* Instigator, struct USpellToolRecord* SpellToolRecord, struct FName SpellType, struct FGameplayTagContainer Impact, struct FVector& MunitionLocation); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnOverlappedBySpell // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnAffectedBySpellEnd(struct ASpellTool* SpellTool, struct AActor* Instigator, struct USpellToolRecord* SpellToolRecord, struct FName SpellType, struct FGameplayTagContainer Impact); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAffectedBySpellEnd // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void AudioStateHeartbeat(enum class ENPC_AudioState State); // Function BP_Enemy_Character.BP_Enemy_Character_C.AudioStateHeartbeat // (BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnAffectedBySpell(struct ASpellTool* SpellTool, struct AActor* Instigator, struct TArray<struct UInteractionArchitectAsset*>& DataAssets, struct USpellToolRecord* SpellToolRecord, struct FName SpellType, struct FGameplayTagContainer Impact, struct FHitResult& Hit, struct FVector& ImpactDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnAffectedBySpell // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void OnArrestoMomentumEnd(struct AActor* Instigator, struct UArrestoMomentumComponent* ArrestoMomentumComponent); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnArrestoMomentumEnd // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void OnArrestoMomentumBegin(struct AActor* Instigator, struct UArrestoMomentumComponent* ArrestoMomentumComponent, float TimeDilation); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnArrestoMomentumBegin // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void NewDeathFade(); // Function BP_Enemy_Character.BP_Enemy_Character_C.NewDeathFade // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_Enemy_Character(int32_t EntryPoint); // Function BP_Enemy_Character.BP_Enemy_Character_C.ExecuteUbergraph_BP_Enemy_Character // (Final|UbergraphFunction|HasDefaults) // @ game+0x3c2e300
	void OnCharacterHitBySpell__DelegateSignature(struct ASpellTool* SpellTool, struct AActor* Instigator, struct USpellToolRecord* SpellToolRecord, struct FName SpellType, struct FHitResult Hit, struct FVector ImpactDirection); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnCharacterHitBySpell__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnSpawnFinished__DelegateSignature(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnSpawnFinished__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnZeroHealth__DelegateSignature(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnZeroHealth__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
	void OnDeath__DelegateSignature(); // Function BP_Enemy_Character.BP_Enemy_Character_C.OnDeath__DelegateSignature // (Public|Delegate|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
};

