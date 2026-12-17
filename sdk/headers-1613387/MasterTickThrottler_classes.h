// Class MasterTickThrottler.Interface_TickThrottlerKeepAlive
// Size: 0x28 (Inherited: 0x28)
struct UInterface_TickThrottlerKeepAlive : UInterface {

	void TickThrottler_WakeUp(float DistanceSquaredToCamera); // Function MasterTickThrottler.Interface_TickThrottlerKeepAlive.TickThrottler_WakeUp // (Native|Event|Public|BlueprintEvent) // @ game+0x10dc000
	void TickThrottler_KeepAlive(float DeltaTime, float DistanceSquaredToCamera); // Function MasterTickThrottler.Interface_TickThrottlerKeepAlive.TickThrottler_KeepAlive // (Native|Event|Public|BlueprintEvent) // @ game+0x10dbf30
	void TickThrottler_GoToSleep(float DistanceSquaredToCamera); // Function MasterTickThrottler.Interface_TickThrottlerKeepAlive.TickThrottler_GoToSleep // (Native|Event|Public|BlueprintEvent) // @ game+0x10dbeb0
};

// Class MasterTickThrottler.MasterTickThrottlerSingleton
// Size: 0x2f8 (Inherited: 0x248)
struct AMasterTickThrottlerSingleton : AActor {
	struct TMap<struct TWeakObjectPtr<struct AActor>, struct FMasterTickThrottlerTracker> ThrottleActors; // 0x248(0x50)
	struct TMap<struct TWeakObjectPtr<struct UActorComponent>, struct FMasterTickThrottlerTracker> ThrottleComponents; // 0x298(0x50)
	struct FVector LastEye; // 0x2e8(0x0c)
	bool bLastEyeValid; // 0x2f4(0x01)
	char pad_2F5[0x3]; // 0x2f5(0x03)

	void RemoveManagedComponent(struct UActorComponent* Component); // Function MasterTickThrottler.MasterTickThrottlerSingleton.RemoveManagedComponent // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10dbe30
	void RemoveManagedActor(struct AActor* Actor); // Function MasterTickThrottler.MasterTickThrottlerSingleton.RemoveManagedActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10dbdb0
	void IsManagedComponent(struct UActorComponent* Component, bool& bIsManaged); // Function MasterTickThrottler.MasterTickThrottlerSingleton.IsManagedComponent // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x10dbce0
	void IsManagedActor(struct AActor* Actor, bool& bIsManaged); // Function MasterTickThrottler.MasterTickThrottlerSingleton.IsManagedActor // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x10dbc10
	void IsComponentThrottled(struct UActorComponent* Component, bool& bIsThrottled); // Function MasterTickThrottler.MasterTickThrottlerSingleton.IsComponentThrottled // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x10dbb40
	void IsActorThrottled(struct AActor* Actor, bool& bIsThrottled); // Function MasterTickThrottler.MasterTickThrottlerSingleton.IsActorThrottled // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x10dba70
	void EnableComponentThrottling(struct UActorComponent* Component, bool bEnable); // Function MasterTickThrottler.MasterTickThrottlerSingleton.EnableComponentThrottling // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10db9b0
	void EnableActorThrottling(struct AActor* Actor, bool bEnable); // Function MasterTickThrottler.MasterTickThrottlerSingleton.EnableActorThrottling // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10db8f0
	void DisableComponentThrottling(struct UActorComponent* Component); // Function MasterTickThrottler.MasterTickThrottlerSingleton.DisableComponentThrottling // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10db870
	void DisableActorThrottling(struct AActor* Actor); // Function MasterTickThrottler.MasterTickThrottlerSingleton.DisableActorThrottling // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10db7f0
	void AddManagedComponent(struct UActorComponent* Component, struct FMasterTickThrottlerSettings& Settings); // Function MasterTickThrottler.MasterTickThrottlerSingleton.AddManagedComponent // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x10db710
	void AddManagedActor(struct AActor* Actor, struct FMasterTickThrottlerSettings& Settings); // Function MasterTickThrottler.MasterTickThrottlerSingleton.AddManagedActor // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x10db630
};

// Class MasterTickThrottler.MasterTickThrottlerSingletonEditorUpdate
// Size: 0xe0 (Inherited: 0xd0)
struct UMasterTickThrottlerSingletonEditorUpdate : UActorComponent {
	char pad_D0[0x10]; // 0xd0(0x10)
};

