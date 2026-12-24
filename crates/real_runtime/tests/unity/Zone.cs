using UnityEngine;

// Triggers, collisions and the mouse.
public class Zone : MonoBehaviour
{
    int stays;

    void OnTriggerEnter(Collider other) { Debug.Log(name + " in: " + other.name + " " + other.attachedRigidbody.name); stays = 0; }
    void OnTriggerStay(Collider other) { stays++; }
    void OnTriggerExit(Collider other) { Debug.Log(name + " out: " + other.name + (stays > 3 ? " stayed" : " ran")); }

    void OnMouseEnter() { Debug.Log("mouse over " + name); }
    void OnMouseDown() { Debug.Log("mouse down " + Input.mousePosition); }
    void OnMouseUp() { Debug.Log("mouse up"); }
    void OnMouseExit() { Debug.Log("mouse gone"); }
}
