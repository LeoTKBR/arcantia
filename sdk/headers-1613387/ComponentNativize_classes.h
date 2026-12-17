// Class ComponentNativize.MobilityOverrider
// Size: 0x28 (Inherited: 0x28)
struct UMobilityOverrider : UObject {

	void ComponentOverrideMobility(struct USceneComponent* SceneComponent, enum class EMobilityOverride mobilityOverride, enum class EMobilityOverride lightMobilityOverride, bool includeChildren); // Function ComponentNativize.MobilityOverrider.ComponentOverrideMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f64650
	void ActorOverrideMobility(struct AActor* Actor, enum class EMobilityOverride mobilityOverride, enum class EMobilityOverride lightMobilityOverride, bool includeChildren); // Function ComponentNativize.MobilityOverrider.ActorOverrideMobility // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f64470
};

// Class ComponentNativize.NativeSplitterBlueprintLibrary
// Size: 0x28 (Inherited: 0x28)
struct UNativeSplitterBlueprintLibrary : UBlueprintFunctionLibrary {

	bool RequiresOverrideVertexColorsFixup(struct UStaticMeshComponent* StaticMeshComponent); // Function ComponentNativize.NativeSplitterBlueprintLibrary.RequiresOverrideVertexColorsFixup // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f645c0
	bool RemoveInstanceVertexColorsFromLOD(struct UStaticMeshComponent* StaticMeshComponent, int32_t LODToRemoveColorsFrom); // Function ComponentNativize.NativeSplitterBlueprintLibrary.RemoveInstanceVertexColorsFromLOD // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f64a10
	bool RemoveInstanceVertexColors(struct UStaticMeshComponent* StaticMeshComponent); // Function ComponentNativize.NativeSplitterBlueprintLibrary.RemoveInstanceVertexColors // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f645c0
	bool FixupOverrideColorsIfNecessary(struct UStaticMeshComponent* StaticMeshComponent, bool bRebuildingStaticMesh); // Function ComponentNativize.NativeSplitterBlueprintLibrary.FixupOverrideColorsIfNecessary // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f64940
	bool CopyProperties(struct UActorComponent* SourceComponent, struct UActorComponent* TargetComponent); // Function ComponentNativize.NativeSplitterBlueprintLibrary.CopyProperties // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f64870
	bool CopyInstanceVertexColorsIfCompatible(struct UStaticMeshComponent* SourceComponent, struct UStaticMeshComponent* TargetComponent); // Function ComponentNativize.NativeSplitterBlueprintLibrary.CopyInstanceVertexColorsIfCompatible // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f647a0
	bool CachePaintedDataIfNecessary(struct UStaticMeshComponent* StaticMeshComponent); // Function ComponentNativize.NativeSplitterBlueprintLibrary.CachePaintedDataIfNecessary // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1f645c0
};

