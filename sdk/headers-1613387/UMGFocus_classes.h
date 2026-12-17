// Class UMGFocus.UMGFocusManager
// Size: 0x30 (Inherited: 0x28)
struct UUMGFocusManager : UObject {
	struct AUMGInputManager* UMGInputManager; // 0x28(0x08)
};

// Class UMGFocus.UMGFocusWidget
// Size: 0x2c8 (Inherited: 0x268)
struct UUMGFocusWidget : UUserWidget {
	int32_t FocusInputPriority; // 0x268(0x04)
	char pad_26C[0x4]; // 0x26c(0x04)
	struct TArray<enum class EUMGInputAction> FocusInputActions; // 0x270(0x10)
	struct TArray<enum class EUMGInputAxis> FocusInputAxis; // 0x280(0x10)
	struct FUMGConsolidatedAxisInputData ConsolidatedAxisInputData; // 0x290(0x30)
	bool bHasFocus; // 0x2c0(0x01)
	char pad_2C1[0x7]; // 0x2c1(0x07)

	void UnregisterUMGTouchAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.UnregisterUMGTouchAction // (Final|Native|Public|BlueprintCallable) // @ game+0x212b0e0
	void UnregisterUMGInputAxis(enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGFocusWidget.UnregisterUMGInputAxis // (Final|Native|Public|BlueprintCallable) // @ game+0x212aea0
	void UnregisterUMGInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.UnregisterUMGInputAction // (Final|Native|Public|BlueprintCallable) // @ game+0x212ace0
	void UnregisterAllUMGInputAxis(); // Function UMGFocus.UMGFocusWidget.UnregisterAllUMGInputAxis // (Final|Native|Public|BlueprintCallable) // @ game+0x212a980
	void UnregisterAllUMGInputActions(enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.UnregisterAllUMGInputActions // (Final|Native|Public|BlueprintCallable) // @ game+0x212a900
	void RegisterUMGTouchAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.RegisterUMGTouchAction // (Final|Native|Public|BlueprintCallable) // @ game+0x212a830
	void RegisterUMGInputAxis(enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGFocusWidget.RegisterUMGInputAxis // (Final|Native|Public|BlueprintCallable) // @ game+0x212a690
	void RegisterUMGInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.RegisterUMGInputAction // (Final|Native|Public|BlueprintCallable) // @ game+0x212a4d0
	void RegisterAllUMGInputAxis(); // Function UMGFocus.UMGFocusWidget.RegisterAllUMGInputAxis // (Final|Native|Public|BlueprintCallable) // @ game+0x212a170
	void RegisterAllUMGInputActions(enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.RegisterAllUMGInputActions // (Final|Native|Public|BlueprintCallable) // @ game+0x212a0f0
	void LoseFocus(); // Function UMGFocus.UMGFocusWidget.LoseFocus // (Native|Public|BlueprintCallable) // @ game+0x2129e60
	bool HasFocus(); // Function UMGFocus.UMGFocusWidget.HasFocus // (Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x2129e30
	bool BlueprintOnUMGInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGFocusWidget.BlueprintOnUMGInputAction // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void BlueprintFocusLost(); // Function UMGFocus.UMGFocusWidget.BlueprintFocusLost // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void BlueprintFocusAcquired(); // Function UMGFocus.UMGFocusWidget.BlueprintFocusAcquired // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void BlueprintConsolidatedUMGInputAxis(struct FUMGConsolidatedAxisInputData& AxisInputData); // Function UMGFocus.UMGFocusWidget.BlueprintConsolidatedUMGInputAxis // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void AcquireFocus(); // Function UMGFocus.UMGFocusWidget.AcquireFocus // (Native|Public|BlueprintCallable) // @ game+0x2129a30
};

// Class UMGFocus.UMGInputManager
// Size: 0x430 (Inherited: 0x248)
struct AUMGInputManager : AActor {
	enum class EUMGInputAction ReferenceUMGInputAction; // 0x248(0x01)
	enum class EUMGInputAxis ReferenceUMGInputAxis; // 0x249(0x01)
	char pad_24A[0xf6]; // 0x24a(0xf6)
	struct TMap<struct FUMGInputActionInfo, struct FUMGInputListenerStack> UMGInputActionListeners; // 0x340(0x50)
	struct TMap<enum class EUMGInputAxis, struct FUMGInputListenerStack> UMGInputAxisListeners; // 0x390(0x50)
	struct TMap<struct FUMGInputActionInfo, struct FUMGInputListenerStack> UMGTouchListeners; // 0x3e0(0x50)

	void UnregisterUMGTouch(struct FUMGInputListener& InputListener, enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.UnregisterUMGTouch // (Final|Native|Public|HasOutParms) // @ game+0x212afc0
	void UnregisterUMGInputListener(struct FUMGInputListener& InputListener); // Function UMGFocus.UMGInputManager.UnregisterUMGInputListener // (Final|Native|Public|HasOutParms) // @ game+0x212af20
	void UnregisterUMGInputAxis(struct FUMGInputListener& InputListener, enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGInputManager.UnregisterUMGInputAxis // (Final|Native|Public|HasOutParms) // @ game+0x212adb0
	void UnregisterUMGInputAction(struct FUMGInputListener& InputListener, enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.UnregisterUMGInputAction // (Final|Native|Public|HasOutParms) // @ game+0x212abc0
	void UnregisterInputTouch(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.UnregisterInputTouch // (Final|Native|Protected) // @ game+0x212aaf0
	void UnregisterInputAxis(enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGInputManager.UnregisterInputAxis // (Final|Native|Protected) // @ game+0x212aa70
	void UnregisterInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.UnregisterInputAction // (Final|Native|Protected) // @ game+0x212a9a0
	void RegisterUMGTouch(struct FUMGInputListener& InputListener, enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.RegisterUMGTouch // (Final|Native|Public|HasOutParms) // @ game+0x212a710
	void RegisterUMGInputAxis(struct FUMGInputListener& InputListener, enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGInputManager.RegisterUMGInputAxis // (Final|Native|Public|HasOutParms) // @ game+0x212a5a0
	void RegisterUMGInputAction(struct FUMGInputListener& InputListener, enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.RegisterUMGInputAction // (Final|Native|Public|HasOutParms) // @ game+0x212a3b0
	void RegisterInputTouch(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.RegisterInputTouch // (Final|Native|Protected) // @ game+0x212a2e0
	void RegisterInputAxis(enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGInputManager.RegisterInputAxis // (Final|Native|Protected) // @ game+0x212a260
	void RegisterInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.RegisterInputAction // (Final|Native|Protected) // @ game+0x212a190
	void OnTouchAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.OnTouchAction // (Final|Native|Public) // @ game+0x212a020
	void OnInputAxis(enum class EUMGInputAxis InputAxis, float AxisValue); // Function UMGFocus.UMGInputManager.OnInputAxis // (Final|Native|Public) // @ game+0x2129f50
	void OnInputAction(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.OnInputAction // (Final|Native|Public) // @ game+0x2129e80
	struct FString GetInputAxisEnumValueAsString(enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGInputManager.GetInputAxisEnumValueAsString // (Final|Native|Public) // @ game+0x2129d50
	struct FString GetInputActionEnumValueAsString(enum class EUMGInputAction InputAction); // Function UMGFocus.UMGInputManager.GetInputActionEnumValueAsString // (Final|Native|Public) // @ game+0x2129c70
	void CreateTouchActionBinding(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.CreateTouchActionBinding // (Final|Native|Protected) // @ game+0x2129ba0
	void CreateInputAxisBinding(enum class EUMGInputAxis InputAxis); // Function UMGFocus.UMGInputManager.CreateInputAxisBinding // (Final|Native|Protected) // @ game+0x2129b20
	void CreateInputActionBinding(enum class EUMGInputAction InputAction, enum class EInputEvent InputEvent); // Function UMGFocus.UMGInputManager.CreateInputActionBinding // (Final|Native|Protected) // @ game+0x2129a50
};

